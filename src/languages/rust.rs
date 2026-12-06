use std::path::PathBuf;

use crate::error::{MuktiError, Result};
use crate::languages::{compile_step, exe_filename, PreparedEnv};
use crate::runtime::process::{run_subprocess, ProcessConfig, StreamMode};
use crate::runtime::resolver::find_executable;

const MUKTI_RUST_SDK: &str = r#"pub fn input_raw() -> String {
    match std::env::var("MUKTI_INPUT_FILE") {
        Ok(path) => std::fs::read_to_string(path).unwrap_or_else(|_| "null".to_string()),
        Err(_) => "null".to_string(),
    }
}

pub fn emit_raw(json: &str) {
    if let Ok(path) = std::env::var("MUKTI_OUTPUT_FILE") {
        let _ = std::fs::write(path, json);
    }
}

pub fn args_raw() -> String {
    std::env::var("MUKTI_ARGS_JSON").unwrap_or_else(|_| "[]".to_string())
}

pub fn env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

pub fn log(msg: &str) {
    println!("[Mukti] {msg}");
}

pub fn exit(code: i32) -> ! {
    std::process::exit(code)
}

pub fn call_raw(script: &str, args: &[&str]) -> Result<String, String> {
    let bin = std::env::var("MUKTI_BIN").unwrap_or_else(|_| "mksh".to_string());
    let mut cmd = std::process::Command::new(bin);
    cmd.args(["run", "--json", "--quiet", script]);
    if !args.is_empty() {
        cmd.arg("--");
        cmd.args(args);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
"#;

fn extract_cargo_deps(code: &str) -> Vec<String> {
    let mut specs = Vec::new();
    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(rest) = t.strip_prefix("//") {
            if let Some(raw_deps) = rest.trim().strip_prefix("cargo-deps:") {
                specs.extend(split_top_level_commas(raw_deps));
            }
        } else {
            break;
        }
    }
    specs
}

fn split_top_level_commas(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_quotes = false;
    let mut prev_escape = false;

    for ch in input.chars() {
        if in_quotes {
            current.push(ch);
            if ch == '"' && !prev_escape {
                in_quotes = false;
            }
            prev_escape = ch == '\\' && !prev_escape;
            continue;
        }
        match ch {
            '"' => {
                in_quotes = true;
                current.push(ch);
            }
            '{' | '[' | '(' => {
                depth += 1;
                current.push(ch);
            }
            '}' | ']' | ')' => {
                depth = (depth - 1).max(0);
                current.push(ch);
            }
            ',' if depth == 0 => {
                let item = current.trim();
                if !item.is_empty() {
                    parts.push(item.to_string());
                }
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        parts.push(tail.to_string());
    }
    parts
}

pub fn compile(ctx: &PreparedEnv<'_>) -> Result<PathBuf> {
    let cargo_deps = extract_cargo_deps(&ctx.block.code);
    if !cargo_deps.is_empty() {
        return compile_with_cargo(ctx, &cargo_deps);
    }

    let rlib_path = ctx.work_dir.join("libmukti.rlib");
    if !rlib_path.exists() {
        let sdk_path = ctx.work_dir.join("mukti_sdk.rs");
        std::fs::write(&sdk_path, MUKTI_RUST_SDK)
            .map_err(|e| MuktiError::io("Failed to write Rust SDK helper", e))?;
        let sdk_args = vec![
            "--edition".to_string(),
            "2021".to_string(),
            "--crate-name".to_string(),
            "mukti".to_string(),
            "--crate-type".to_string(),
            "rlib".to_string(),
            sdk_path.to_string_lossy().into_owned(),
            "-o".to_string(),
            rlib_path.to_string_lossy().into_owned(),
        ];
        compile_step(&ctx.runtime.executable, &sdk_args, None, ctx)?;
    }

    let src_path = ctx.work_dir.join(format!("block_{}.rs", ctx.block.index));
    let bin_path = ctx
        .work_dir
        .join(exe_filename(&format!("block_{}_rs", ctx.block.index)));
    std::fs::write(&src_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write Rust block", e))?;

    let compile_args = vec![
        "--edition".to_string(),
        "2021".to_string(),
        src_path.to_string_lossy().into_owned(),
        "--extern".to_string(),
        format!("mukti={}", rlib_path.display()),
        "-o".to_string(),
        bin_path.to_string_lossy().into_owned(),
    ];
    compile_step(&ctx.runtime.executable, &compile_args, None, ctx)?;
    Ok(bin_path)
}

fn compile_with_cargo(ctx: &PreparedEnv<'_>, cargo_deps: &[String]) -> Result<PathBuf> {
    let cargo_bin = find_executable(&["cargo"]).ok_or_else(|| MuktiError::RuntimeNotFound {
        language: "Rust (cargo)".into(),
        candidates: vec!["cargo".into()],
    })?;

    let mukti_crate_dir = ctx.work_dir.join("mukti_crate");
    std::fs::create_dir_all(mukti_crate_dir.join("src"))
        .map_err(|e| MuktiError::io("Failed creating mukti_crate", e))?;
    std::fs::write(
        mukti_crate_dir.join("Cargo.toml"),
        "[package]\nname = \"mukti\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .map_err(|e| MuktiError::io("Failed writing mukti_crate Cargo.toml", e))?;
    std::fs::write(mukti_crate_dir.join("src/lib.rs"), MUKTI_RUST_SDK)
        .map_err(|e| MuktiError::io("Failed writing mukti_crate lib.rs", e))?;

    let pkg_dir = ctx
        .work_dir
        .join(format!("rust_cargo_{}", ctx.block.index));
    std::fs::create_dir_all(pkg_dir.join("src"))
        .map_err(|e| MuktiError::io("Failed creating temporary Cargo package", e))?;

    let mut manifest = format!(
        "[package]\nname = \"mukti_rust_block\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nmukti = {{ path = {:?} }}\n",
        mukti_crate_dir.to_string_lossy()
    );
    for dep in cargo_deps {
        manifest.push_str(dep);
        manifest.push('\n');
    }

    std::fs::write(pkg_dir.join("Cargo.toml"), manifest)
        .map_err(|e| MuktiError::io("Failed writing block Cargo.toml", e))?;
    std::fs::write(pkg_dir.join("src/main.rs"), &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed writing block main.rs", e))?;

    let target_dir = ctx
        .cache_dir
        .and_then(|d| d.parent().map(|p| p.join("cargo-target")))
        .unwrap_or_else(|| ctx.work_dir.join("cargo-target"));

    let env = vec![(
        "CARGO_TARGET_DIR".to_string(),
        target_dir.to_string_lossy().into_owned(),
    )];

    let offline_cfg = ProcessConfig {
        timeout: ctx.timeout,
        max_output_bytes: ctx.max_output_bytes,
        working_dir: Some(pkg_dir.clone()),
        env: env.clone(),
        stream: StreamMode::Buffered,
    };

    let offline_args = vec!["build".to_string(), "--quiet".to_string(), "--offline".to_string()];
    let mut out = run_subprocess(
        &cargo_bin,
        &offline_args,
        &offline_cfg,
        Some((ctx.block.language, ctx.block.index)),
    )?;

    if out.exit_code != Some(0) {
        let online_args = vec!["build".to_string(), "--quiet".to_string()];
        let retry = run_subprocess(
            &cargo_bin,
            &online_args,
            &offline_cfg,
            Some((ctx.block.language, ctx.block.index)),
        )?;
        if retry.exit_code == Some(0) {
            out = retry;
        }
    }

    if out.exit_code != Some(0) {
        return Err(MuktiError::Compilation {
            language: "Rust (cargo)".into(),
            block_index: ctx.block.index,
            start_line: ctx.block.start_line,
            stderr: out.stderr,
        });
    }

    Ok(target_dir
        .join("debug")
        .join(exe_filename("mukti_rust_block")))
}
