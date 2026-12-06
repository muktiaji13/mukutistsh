use crate::error::{MuktiError, Result};
use crate::languages::node::{looks_like_esm, setup_js_workspace};
use crate::languages::{run_block_command, PreparedEnv};
use crate::runtime::process::ProcessOutput;

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let (preload_path, extra_env) = setup_js_workspace(ctx)?;
    let runner_stem = ctx
        .runtime
        .executable
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("node")
        .to_ascii_lowercase();

    if runner_stem.starts_with("bun") {
        let script_path = ctx.work_dir.join(format!("block_{}.ts", ctx.block.index));
        std::fs::write(&script_path, &ctx.block.code)
            .map_err(|e| MuktiError::io("Failed to write TypeScript block", e))?;
        let args = vec![
            "--preload".to_string(),
            preload_path.to_string_lossy().into_owned(),
            script_path.to_string_lossy().into_owned(),
        ];
        return run_block_command(&ctx.runtime.executable, &args, extra_env, ctx);
    }

    if runner_stem.starts_with("tsx") {
        let script_path = ctx.work_dir.join(format!("block_{}.ts", ctx.block.index));
        std::fs::write(&script_path, &ctx.block.code)
            .map_err(|e| MuktiError::io("Failed to write TypeScript block", e))?;
        let args = vec![
            "--require".to_string(),
            preload_path.to_string_lossy().into_owned(),
            script_path.to_string_lossy().into_owned(),
        ];
        return run_block_command(&ctx.runtime.executable, &args, extra_env, ctx);
    }

    let ext = if ctx.block.code.contains("require(") && !looks_like_esm(&ctx.block.code) {
        "cts"
    } else {
        "mts"
    };
    let script_path = ctx
        .work_dir
        .join(format!("block_{}.{ext}", ctx.block.index));
    std::fs::write(&script_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write TypeScript block", e))?;

    let args = vec![
        "--no-warnings".to_string(),
        "-r".to_string(),
        preload_path.to_string_lossy().into_owned(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&ctx.runtime.executable, &args, extra_env, ctx)
}
