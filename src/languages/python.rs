use std::path::{Path, PathBuf};

use crate::error::{MuktiError, Result};
use crate::languages::{
    effective_project_dir, find_ancestor_entry, run_block_command, PreparedEnv,
};
use crate::runtime::process::ProcessOutput;

const PY_RUNNER: &str = r#"import json
import os
import subprocess
import sys
import types

for _extra_dir in [os.getcwd(), os.environ.get("MUKTI_PROJECT_DIR", "")]:
    if _extra_dir and os.path.isdir(_extra_dir) and _extra_dir not in sys.path:
        sys.path.insert(0, _extra_dir)

class _MuktiAPI:
    def input(self):
        p = os.environ.get("MUKTI_INPUT_FILE", "")
        if not p or not os.path.exists(p):
            return None
        with open(p, "r", encoding="utf-8") as f:
            raw = f.read().strip()
        return json.loads(raw) if raw else None

    def emit(self, value):
        p = os.environ.get("MUKTI_OUTPUT_FILE", "")
        if not p:
            return
        with open(p, "w", encoding="utf-8") as f:
            json.dump(value, f)

    def args(self):
        raw = os.environ.get("MUKTI_ARGS_JSON", "[]")
        return json.loads(raw)

    def env(self, key, default=None):
        return os.environ.get(key, default)

    def log(self, *parts):
        print("[Mukti]", *parts)

    def exit(self, code=0):
        sys.exit(int(code))

    def call(self, script_path, *call_args):
        bin_path = os.environ.get("MUKTI_BIN", "mksh")
        str_args = [a if isinstance(a, str) else json.dumps(a) for a in call_args]
        cmd = [bin_path, "run", "--json", "--quiet", script_path]
        if str_args:
            cmd.append("--")
            cmd.extend(str_args)
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode != 0:
            raise RuntimeError(res.stderr.strip() or f"mukti.call failed ({res.returncode})")
        return json.loads(res.stdout).get("final_output")

_api = _MuktiAPI()
_mod = types.ModuleType("mukti")
_mod.input = _api.input
_mod.emit = _api.emit
_mod.args = _api.args
_mod.env = _api.env
_mod.log = _api.log
_mod.exit = _api.exit
_mod.call = _api.call
sys.modules["mukti"] = _mod

_script = sys.argv[1]
with open(_script, "r", encoding="utf-8") as f:
    _compiled = compile(f.read(), _script, "exec")
_ns = {"__name__": "__main__", "__file__": _script, "mukti": _api}
exec(_compiled, _ns, _ns)
"#;

fn venv_python_in(venv_dir: &Path) -> Option<PathBuf> {
    let candidates = if cfg!(windows) {
        vec![
            venv_dir.join("Scripts").join("python.exe"),
            venv_dir.join("bin").join("python3"),
        ]
    } else {
        vec![
            venv_dir.join("bin").join("python3"),
            venv_dir.join("bin").join("python"),
        ]
    };
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_python_executable(ctx: &PreparedEnv<'_>) -> PathBuf {
    if let Ok(venv) = std::env::var("VIRTUAL_ENV") {
        if let Some(py) = venv_python_in(Path::new(&venv)) {
            return py;
        }
    }
    if let Some(proj) = effective_project_dir(ctx) {
        for dir_name in [".venv", "venv"] {
            if let Some(venv_dir) = find_ancestor_entry(&proj, dir_name) {
                if let Some(py) = venv_python_in(&venv_dir) {
                    return py;
                }
            }
        }
    }
    ctx.runtime.executable.clone()
}

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let runner_path = ctx.work_dir.join("mukti_py_runner.py");
    if !runner_path.exists() {
        std::fs::write(&runner_path, PY_RUNNER)
            .map_err(|e| MuktiError::io("Failed to write Python runner", e))?;
    }

    let script_path = ctx.work_dir.join(format!("block_{}.py", ctx.block.index));
    std::fs::write(&script_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write Python block", e))?;

    let py_exe = resolve_python_executable(ctx);
    let args = vec![
        "-u".to_string(),
        runner_path.to_string_lossy().into_owned(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&py_exe, &args, Vec::new(), ctx)
}
