use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::Result;
use crate::languages::{execute_block, run_block_command, PreparedEnv};
use crate::runtime::ipc::IpcContext;
use crate::runtime::process::DEFAULT_MAX_OUTPUT_BYTES;
use crate::runtime::resolver::{resolve_all_required, RuntimeSpec};
use crate::runtime::scheduler::execute_parallel;
use crate::script::block::{Language, ScriptBlock};
use crate::script::validator::validate_script;

#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    pub timeout_secs: Option<u64>,
    pub max_output_bytes: usize,
    pub args: Vec<String>,
    pub stop_on_error: bool,
    pub quiet: bool,
    pub working_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
    pub parallel: bool,
    pub max_jobs: Option<usize>,
    pub extra_env: Vec<(String, String)>,
    pub precompiled_binaries: HashMap<usize, PathBuf>,
    pub stream_live: bool,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            timeout_secs: Some(60),
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            args: Vec::new(),
            stop_on_error: true,
            quiet: false,
            working_dir: None,
            cache_dir: None,
            parallel: false,
            max_jobs: None,
            extra_env: Vec::new(),
            precompiled_binaries: HashMap::new(),
            stream_live: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlockResult {
    pub block_index: usize,
    pub language: Language,
    pub stdout: String,
    pub stderr: String,
    pub emitted: Option<serde_json::Value>,
    pub exit_code: i32,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExecutionSummary {
    pub blocks_executed: usize,
    pub results: Vec<BlockResult>,
    pub final_output: Option<serde_json::Value>,
    pub had_failures: bool,
}

/// Validate, lazily resolve runtimes, and execute `.mkti` blocks (sequential by default).
pub fn execute_script(
    script_path: &Path,
    blocks: &[ScriptBlock],
    options: &ExecutionOptions,
) -> Result<ExecutionSummary> {
    let _ = validate_script(blocks)?;

    // Only resolve host compilers/interpreters for blocks that are NOT precompiled
    let mut needed_langs = Vec::new();
    for b in blocks {
        if !options.precompiled_binaries.contains_key(&b.index)
            && !needed_langs.contains(&b.language)
        {
            needed_langs.push(b.language);
        }
    }
    let resolved = resolve_all_required(&needed_langs)?;
    let runtime_map: HashMap<Language, RuntimeSpec> =
        resolved.into_iter().map(|spec| (spec.language, spec)).collect();

    if options.parallel {
        return execute_parallel(script_path, blocks, &runtime_map, options);
    }

    let mut ipc = IpcContext::new(options.args.clone())?;
    let timeout = options.timeout_secs.map(Duration::from_secs);
    let mut results = Vec::with_capacity(blocks.len());
    let mut had_failures = false;

    for block in blocks {
        let ipc_paths = ipc.prepare_block_files(block.index)?;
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
                .expect("non-precompiled language was resolved")
        };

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

        let exec_outcome = if let Some(bin) = precompiled_path {
            run_block_command(bin, &[], Vec::new(), &env)
        } else {
            execute_block(&env)
        };

        match exec_outcome {
            Ok(output) => {
                let emitted = ipc.collect_block_output(&ipc_paths)?;
                results.push(BlockResult {
                    block_index: block.index,
                    language: block.language,
                    stdout: output.stdout,
                    stderr: output.stderr,
                    emitted,
                    exit_code: output.exit_code.unwrap_or(0),
                    error: None,
                });
            }
            Err(err) => {
                if options.stop_on_error {
                    return Err(err);
                }
                had_failures = true;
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

    Ok(ExecutionSummary {
        blocks_executed: results.len(),
        results,
        final_output: ipc.final_output(),
        had_failures,
    })
}
