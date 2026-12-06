use std::collections::HashMap;
use std::path::Path;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
};
use std::time::Duration;

use crate::error::Result;
use crate::languages::{execute_block, run_block_command, PreparedEnv};
use crate::runtime::executor::{BlockResult, ExecutionOptions, ExecutionSummary};
use crate::runtime::ipc::IpcContext;
use crate::runtime::resolver::RuntimeSpec;
use crate::script::block::{Language, ScriptBlock};

/// Execute independent blocks across a bounded worker pool and aggregate outputs in order.
pub fn execute_parallel(
    script_path: &Path,
    blocks: &[ScriptBlock],
    runtime_map: &HashMap<Language, RuntimeSpec>,
    options: &ExecutionOptions,
) -> Result<ExecutionSummary> {
    let default_jobs = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2);
    let worker_count = options
        .max_jobs
        .unwrap_or(default_jobs)
        .max(1)
        .min(blocks.len().max(1));

    let next_index = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<Result<BlockResult>>>> =
        Mutex::new((0..blocks.len()).map(|_| None).collect());
    let timeout = options.timeout_secs.map(Duration::from_secs);

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| loop {
                let idx = next_index.fetch_add(1, Ordering::SeqCst);
                if idx >= blocks.len() {
                    break;
                }
                let block = &blocks[idx];
                let res = run_isolated_block(script_path, block, runtime_map, options, timeout);
                if let Ok(mut guard) = slots.lock() {
                    guard[idx] = Some(res);
                }
            });
        }
    });

    let collected = slots
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let mut results = Vec::with_capacity(blocks.len());
    let mut had_failures = false;
    let mut any_emitted = false;

    for (idx, item) in collected.into_iter().enumerate() {
        let outcome = item.expect("every block index was processed");
        match outcome {
            Ok(block_res) => {
                if block_res.emitted.is_some() {
                    any_emitted = true;
                }
                results.push(block_res);
            }
            Err(err) => {
                if options.stop_on_error {
                    return Err(err);
                }
                had_failures = true;
                let block = &blocks[idx];
                if !options.quiet {
                    eprintln!("[Mukti] Block #{} failed (continuing): {err}", block.index);
                }
                results.push(BlockResult {
                    block_index: block.index,
                    language: block.language,
                    stdout: String::new(),
                    stderr: err.to_string(),
                    emitted: None,
                    exit_code: err.exit_code(),
                    error: Some(err.to_string()),
                });
            }
        }
    }

    let final_output = if any_emitted {
        let arr = results
            .iter()
            .map(|r| r.emitted.clone().unwrap_or(serde_json::Value::Null))
            .collect();
        Some(serde_json::Value::Array(arr))
    } else {
        None
    };

    Ok(ExecutionSummary {
        blocks_executed: results.len(),
        results,
        final_output,
        had_failures,
    })
}

fn run_isolated_block(
    script_path: &Path,
    block: &ScriptBlock,
    runtime_map: &HashMap<Language, RuntimeSpec>,
    options: &ExecutionOptions,
    timeout: Option<Duration>,
) -> Result<BlockResult> {
    let precompiled_path = options.precompiled_binaries.get(&block.index);
    let stub_spec;
    let runtime = if let Some(bin) = precompiled_path {
        stub_spec = RuntimeSpec {
            language: block.language,
            executable: bin.clone(),
        };
        &stub_spec
    } else {
        runtime_map
            .get(&block.language)
            .expect("validated language was resolved")
    };
    let mut ipc = IpcContext::new(options.args.clone())?;
    let ipc_paths = ipc.prepare_block_files(block.index)?;

    let env = PreparedEnv {
        script_path,
        block,
        runtime,
        work_dir: ipc.work_dir(),
        cache_dir: options.cache_dir.as_deref(),
        ipc_paths: &ipc_paths,
        args_json: ipc.args_json(),
        timeout,
        max_output_bytes: options.max_output_bytes,
        working_dir: options.working_dir.as_deref(),
        extra_env: &options.extra_env,
        stream_live: options.stream_live,
    };

    let output = if let Some(bin) = precompiled_path {
        run_block_command(bin, &[], Vec::new(), &env)?
    } else {
        execute_block(&env)?
    };
    let emitted = ipc.collect_block_output(&ipc_paths)?;

    Ok(BlockResult {
        block_index: block.index,
        language: block.language,
        stdout: output.stdout,
        stderr: output.stderr,
        emitted,
        exit_code: output.exit_code.unwrap_or(0),
        error: None,
    })
}
