pub mod c;
pub mod cpp;
pub mod go;
pub mod lua;
pub mod nim;
pub mod node;
pub mod php;
pub mod pwsh;
pub mod python;
pub mod rust;
pub mod sh;
pub mod sql;
pub mod ts;

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::{MuktiError, Result};
use crate::runtime::cache::{compute_cache_key, lookup_cached_binary, store_cached_binary};
use crate::runtime::ipc::BlockIpcPaths;
use crate::runtime::process::{run_subprocess, ProcessConfig, ProcessOutput, StreamMode};
use crate::runtime::resolver::RuntimeSpec;
use crate::script::block::{Language, ScriptBlock};

pub struct PreparedEnv<'a> {
    pub script_path: &'a Path,
    pub block: &'a ScriptBlock,
    pub runtime: &'a RuntimeSpec,
    pub work_dir: &'a Path,
    pub cache_dir: Option<&'a Path>,
    pub ipc_paths: &'a BlockIpcPaths,
    pub args_json: &'a str,
    pub timeout: Option<Duration>,
    pub max_output_bytes: usize,
    pub working_dir: Option<&'a Path>,
    pub extra_env: &'a [(String, String)],
    pub stream_live: bool,
}

pub fn execute_block(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    match ctx.block.language {
        Language::Python => python::run(ctx),
        Language::Node => node::run(ctx),
        Language::TypeScript => ts::run(ctx),
        Language::Shell => sh::run(ctx),
        Language::PowerShell => pwsh::run(ctx),
        Language::Sql => sql::run(ctx),
        Language::Lua => lua::run(ctx),
        Language::Php => php::run(ctx),
        Language::C | Language::Cpp | Language::Rust | Language::Go | Language::Nim => {
            let (bin_path, _) = build_or_get_compiled_binary(ctx)?;
            run_block_command(&bin_path, &[], Vec::new(), ctx)
        }
    }
}

/// Build a compiled language block or reuse a cached binary. Returns `(binary_path, was_cache_hit)`.
pub fn build_or_get_compiled_binary(ctx: &PreparedEnv<'_>) -> Result<(PathBuf, bool)> {
    let key = ctx
        .cache_dir
        .map(|_| compute_cache_key(ctx.block.language, &ctx.runtime.executable, &ctx.block.code));

    if let (Some(cdir), Some(ref k)) = (ctx.cache_dir, &key) {
        if let Some(hit) = lookup_cached_binary(cdir, k, ctx.block.language) {
            return Ok((hit, true));
        }
    }

    let built = match ctx.block.language {
        Language::C => c::compile(ctx)?,
        Language::Cpp => cpp::compile(ctx)?,
        Language::Rust => rust::compile(ctx)?,
        Language::Go => go::compile(ctx)?,
        Language::Nim => nim::compile(ctx)?,
        other => {
            return Err(MuktiError::Validation {
                message: format!("Language '{other}' is interpreted, not compiled"),
            })
        }
    };

    if let (Some(cdir), Some(ref k)) = (ctx.cache_dir, &key) {
        let cached = store_cached_binary(cdir, k, ctx.block.language, &built)?;
        return Ok((cached, false));
    }

    Ok((built, false))
}

pub fn effective_project_dir(ctx: &PreparedEnv<'_>) -> Option<PathBuf> {
    ctx.working_dir
        .map(Path::to_path_buf)
        .or_else(|| {
            ctx.script_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
        })
        .or_else(|| std::env::current_dir().ok())
}

pub fn find_ancestor_entry(start: &Path, entry_name: &str) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        let candidate = dir.join(entry_name);
        if candidate.exists() {
            return Some(candidate);
        }
        cur = dir.parent();
    }
    None
}

pub fn symlink_dir_if_missing(target: &Path, link_path: &Path) {
    if link_path.exists() || !target.exists() {
        return;
    }
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(target, link_path);
    }
    #[cfg(windows)]
    {
        let _ = std::os::windows::fs::symlink_dir(target, link_path);
    }
}

pub fn extract_comment_flags(code: &str) -> Vec<String> {
    let mut flags = Vec::new();
    for line in code.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("//")
            .or_else(|| trimmed.strip_prefix('#'))
        {
            let rest = rest.trim();
            for prefix in ["flags:", "cflags:", "ldflags:"] {
                if let Some(spec) = rest.strip_prefix(prefix) {
                    flags.extend(spec.split_whitespace().map(|s| s.to_string()));
                }
            }
        } else {
            break;
        }
    }
    flags
}

pub fn build_base_env(ctx: &PreparedEnv<'_>) -> Vec<(String, String)> {
    let mukti_bin = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "mksh".to_string());

    let mut env = Vec::new();

    // Auto-load project `.env` without overriding existing host OS environment variables
    if let Some(proj) = effective_project_dir(ctx) {
        if let Some(dotenv_path) = find_ancestor_entry(&proj, ".env") {
            if let Ok(pairs) = crate::utilities::dotenv::load_dotenv_file(&dotenv_path) {
                for (k, v) in pairs {
                    if std::env::var_os(&k).is_none() {
                        env.push((k, v));
                    }
                }
            }
        }
    }

    // Apply explicit `--env-file` pairs
    env.extend_from_slice(ctx.extra_env);

    env.extend([
        ("MUKTI_BIN".into(), mukti_bin),
        ("MUKTI_BYPASS_BUNDLE".into(), "1".into()),
        (
            "MUKTI_SCRIPT".into(),
            ctx.script_path.to_string_lossy().into_owned(),
        ),
        ("MUKTI_BLOCK_INDEX".into(), ctx.block.index.to_string()),
        (
            "MUKTI_BLOCK_LANG".into(),
            ctx.block.language.canonical_name().into(),
        ),
        (
            "MUKTI_INPUT_FILE".into(),
            ctx.ipc_paths.input_file.to_string_lossy().into_owned(),
        ),
        (
            "MUKTI_OUTPUT_FILE".into(),
            ctx.ipc_paths.output_file.to_string_lossy().into_owned(),
        ),
        ("MUKTI_ARGS_JSON".into(), ctx.args_json.to_string()),
    ]);

    if let Some(proj) = effective_project_dir(ctx) {
        env.push((
            "MUKTI_PROJECT_DIR".into(),
            proj.to_string_lossy().into_owned(),
        ));
    }

    env
}

pub fn exe_filename(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

pub fn compile_step(
    compiler: &Path,
    args: &[String],
    compile_cwd: Option<&Path>,
    ctx: &PreparedEnv<'_>,
) -> Result<()> {
    let config = ProcessConfig {
        timeout: ctx.timeout,
        max_output_bytes: ctx.max_output_bytes,
        working_dir: compile_cwd.map(Path::to_path_buf),
        env: Vec::new(),
        stream: StreamMode::Buffered,
    };

    let out = run_subprocess(
        compiler,
        args,
        &config,
        Some((ctx.block.language, ctx.block.index)),
    )?;

    if out.exit_code == Some(0) {
        Ok(())
    } else {
        let details = if out.stderr.trim().is_empty() {
            out.stdout
        } else {
            out.stderr
        };
        Err(MuktiError::Compilation {
            language: ctx.block.language.display_name().to_string(),
            block_index: ctx.block.index,
            start_line: ctx.block.start_line,
            stderr: details,
        })
    }
}

pub fn run_block_command(
    program: &Path,
    args: &[String],
    extra_env: Vec<(String, String)>,
    ctx: &PreparedEnv<'_>,
) -> Result<ProcessOutput> {
    let mut env = build_base_env(ctx);
    env.extend(extra_env);

    let stream = if ctx.stream_live {
        StreamMode::LivePrefixed(ctx.block.language.display_name().to_string())
    } else {
        StreamMode::Buffered
    };

    let config = ProcessConfig {
        timeout: ctx.timeout,
        max_output_bytes: ctx.max_output_bytes,
        working_dir: ctx.working_dir.map(Path::to_path_buf),
        env,
        stream,
    };

    let out = run_subprocess(
        program,
        args,
        &config,
        Some((ctx.block.language, ctx.block.index)),
    )?;

    if out.exit_code == Some(0) {
        Ok(out)
    } else {
        let msg = if out.stderr.trim().is_empty() {
            "non-zero exit status".to_string()
        } else {
            out.stderr.trim().to_string()
        };
        Err(MuktiError::Execution {
            language: ctx.block.language.display_name().to_string(),
            block_index: ctx.block.index,
            start_line: ctx.block.start_line,
            code: out.exit_code,
            message: msg,
        })
    }
}
