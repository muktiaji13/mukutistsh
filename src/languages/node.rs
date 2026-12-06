use std::path::PathBuf;

use crate::error::{MuktiError, Result};
use crate::languages::{
    effective_project_dir, find_ancestor_entry, run_block_command, symlink_dir_if_missing,
    PreparedEnv,
};
use crate::runtime::process::ProcessOutput;

const NODE_PRELOAD: &str = r#"const fs = require("fs");
const { execFile, execFileSync } = require("child_process");

const mukti = {
  input() {
    const p = process.env.MUKTI_INPUT_FILE;
    if (!p || !fs.existsSync(p)) return null;
    const raw = fs.readFileSync(p, "utf8").trim();
    return raw ? JSON.parse(raw) : null;
  },
  emit(value) {
    const p = process.env.MUKTI_OUTPUT_FILE;
    if (!p) return;
    fs.writeFileSync(p, JSON.stringify(value === undefined ? null : value), "utf8");
  },
  args() {
    try {
      return JSON.parse(process.env.MUKTI_ARGS_JSON || "[]");
    } catch {
      return [];
    }
  },
  env(key, fallback = undefined) {
    return Object.prototype.hasOwnProperty.call(process.env, key)
      ? process.env[key]
      : fallback;
  },
  log(...parts) {
    console.log("[Mukti]", ...parts);
  },
  exit(code = 0) {
    process.exit(Number(code) || 0);
  },
  call(scriptPath, ...callArgs) {
    const bin = process.env.MUKTI_BIN || "mksh";
    const strArgs = callArgs.map(a => (typeof a === "string" ? a : JSON.stringify(a)));
    const cli = ["run", "--json", "--quiet", scriptPath, ...(strArgs.length ? ["--", ...strArgs] : [])];
    return new Promise((resolve, reject) => {
      execFile(bin, cli, { maxBuffer: 16 * 1024 * 1024 }, (err, stdout, stderr) => {
        if (err) {
          return reject(new Error((stderr && stderr.trim()) || err.message));
        }
        try {
          resolve(JSON.parse(stdout).final_output);
        } catch (parseErr) {
          reject(parseErr);
        }
      });
    });
  },
  callSync(scriptPath, ...callArgs) {
    const bin = process.env.MUKTI_BIN || "mksh";
    const strArgs = callArgs.map(a => (typeof a === "string" ? a : JSON.stringify(a)));
    const cli = ["run", "--json", "--quiet", scriptPath, ...(strArgs.length ? ["--", ...strArgs] : [])];
    const stdout = execFileSync(bin, cli, { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
    return JSON.parse(stdout).final_output;
  }
};

globalThis.mukti = mukti;
"#;

pub fn looks_like_esm(code: &str) -> bool {
    let has_import_export = code.lines().any(|line| {
        let t = line.trim_start();
        t.starts_with("import ") || t.starts_with("export ")
    });
    has_import_export || (!code.contains("require(") && code.contains("await "))
}

pub fn setup_js_workspace(ctx: &PreparedEnv<'_>) -> Result<(PathBuf, Vec<(String, String)>)> {
    let preload_path = ctx.work_dir.join("mukti_preload.cjs");
    if !preload_path.exists() {
        std::fs::write(&preload_path, NODE_PRELOAD)
            .map_err(|e| MuktiError::io("Failed to write Node preload", e))?;
    }

    let mut extra_env = Vec::new();
    if let Some(proj) = effective_project_dir(ctx) {
        if let Some(node_modules) = find_ancestor_entry(&proj, "node_modules") {
            symlink_dir_if_missing(&node_modules, &ctx.work_dir.join("node_modules"));
            extra_env.push((
                "NODE_PATH".into(),
                node_modules.to_string_lossy().into_owned(),
            ));
        }
    }

    Ok((preload_path, extra_env))
}

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let (preload_path, extra_env) = setup_js_workspace(ctx)?;
    let ext = if looks_like_esm(&ctx.block.code) {
        "mjs"
    } else {
        "cjs"
    };
    let script_path = ctx
        .work_dir
        .join(format!("block_{}.{ext}", ctx.block.index));
    std::fs::write(&script_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write Node block", e))?;

    let args = vec![
        "-r".to_string(),
        preload_path.to_string_lossy().into_owned(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&ctx.runtime.executable, &args, extra_env, ctx)
}
