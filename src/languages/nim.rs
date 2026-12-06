use std::path::PathBuf;

use crate::error::{MuktiError, Result};
use crate::languages::{compile_step, exe_filename, PreparedEnv};

pub fn compile(ctx: &PreparedEnv<'_>) -> Result<PathBuf> {
    let src_path = ctx.work_dir.join(format!("block_{}.nim", ctx.block.index));
    let bin_path = ctx
        .work_dir
        .join(exe_filename(&format!("block_{}_nim", ctx.block.index)));
    std::fs::write(&src_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write Nim block", e))?;

    let compile_args = vec![
        "c".to_string(),
        "--hints:off".to_string(),
        "--verbosity:0".to_string(),
        format!("-o:{}", bin_path.display()),
        src_path.to_string_lossy().into_owned(),
    ];
    compile_step(&ctx.runtime.executable, &compile_args, None, ctx)?;
    Ok(bin_path)
}
