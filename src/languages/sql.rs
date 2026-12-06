use std::path::{Path, PathBuf};

use crate::error::{MuktiError, Result};
use crate::languages::{ build_base_env, effective_project_dir, PreparedEnv };
use crate::runtime::process::{run_subprocess, ProcessConfig, ProcessOutput, StreamMode};

fn extract_db_directive(code: &str) -> Option<String> {
    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(rest) = t.strip_prefix("--") {
            if let Some(db_spec) = rest.trim().strip_prefix("db:") {
                let target = db_spec.trim();
                if !target.is_empty() {
                    return Some(target.to_string());
                }
            }
        } else {
            break;
        }
    }
    None
}

fn resolve_db_target(ctx: &PreparedEnv<'_>) -> Result<String> {
    if let Some(spec) = extract_db_directive(&ctx.block.code)
        .or_else(|| std::env::var("MUKTI_SQLITE_DB").ok().filter(|s| !s.is_empty()))
    {
        if spec == ":memory:" {
            return Ok(spec);
        }
        let p = Path::new(&spec);
        let full: PathBuf = if p.is_absolute() {
            p.to_path_buf()
        } else if let Some(proj) = effective_project_dir(ctx) {
            proj.join(p)
        } else {
            ctx.work_dir.join(p)
        };
        if let Some(parent) = full.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| MuktiError::io("Failed creating SQLite parent dir", e))?;
            }
        }
        return Ok(full.to_string_lossy().into_owned());
    }

    let default_db = if let Some(proj) = effective_project_dir(ctx) {
        let dir = proj.join(".mukti");
        std::fs::create_dir_all(&dir)
            .map_err(|e| MuktiError::io("Failed creating .mukti SQLite dir", e))?;
        dir.join("data.db")
    } else {
        ctx.work_dir.join("data.db")
    };
    Ok(default_db.to_string_lossy().into_owned())
}

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let db_target = resolve_db_target(ctx)?;
    let input_raw = std::fs::read_to_string(&ctx.ipc_paths.input_file)
        .unwrap_or_else(|_| "null".to_string());
    let escaped_input = input_raw.replace('\'', "''");
    let escaped_args = ctx.args_json.replace('\'', "''");

    let sql_path = ctx.work_dir.join(format!("block_{}.sql", ctx.block.index));
    let wrapped_sql = format!(
        "CREATE TEMP TABLE IF NOT EXISTS _mukti_input (raw TEXT);\n\
         DELETE FROM _mukti_input;\n\
         INSERT INTO _mukti_input(raw) VALUES ('{escaped_input}');\n\
         CREATE TEMP TABLE IF NOT EXISTS _mukti_args (raw TEXT);\n\
         DELETE FROM _mukti_args;\n\
         INSERT INTO _mukti_args(raw) VALUES ('{escaped_args}');\n\
         {}\n",
        ctx.block.code
    );
    std::fs::write(&sql_path, wrapped_sql)
        .map_err(|e| MuktiError::io("Failed writing SQL block", e))?;

    let read_cmd = format!(".read {}", sql_path.to_string_lossy().replace('\\', "/"));
    let args = vec![
        "-bail".to_string(),
        "-json".to_string(),
        db_target,
        read_cmd,
    ];

    let config = ProcessConfig {
        timeout: ctx.timeout,
        max_output_bytes: ctx.max_output_bytes,
        working_dir: ctx.working_dir.map(Path::to_path_buf),
        env: build_base_env(ctx),
        stream: if ctx.stream_live {
            StreamMode::LivePrefixed("SQLite".into())
        } else {
            StreamMode::Buffered
        },
    };

    let out = run_subprocess(
        &ctx.runtime.executable,
        &args,
        &config,
        Some((ctx.block.language, ctx.block.index)),
    )?;

    if out.exit_code != Some(0) {
        let msg = if out.stderr.trim().is_empty() {
            "SQLite query failed".to_string()
        } else {
            out.stderr.trim().to_string()
        };
        return Err(MuktiError::Execution {
            language: "SQLite".into(),
            block_index: ctx.block.index,
            start_line: ctx.block.start_line,
            code: out.exit_code,
            message: msg,
        });
    }

    let emitted_json = extract_last_json_result(&out.stdout);
    std::fs::write(&ctx.ipc_paths.output_file, emitted_json)
        .map_err(|e| MuktiError::io("Failed writing SQLite JSON IPC output", e))?;

    Ok(out)
}

fn extract_last_json_result(stdout: &str) -> String {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return "[]".to_string();
    }
    if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
        return trimmed.to_string();
    }
    for line in trimmed.lines().rev() {
        let l = line.trim();
        if !l.is_empty() && serde_json::from_str::<serde_json::Value>(l).is_ok() {
            return l.to_string();
        }
    }
    "[]".to_string()
}
