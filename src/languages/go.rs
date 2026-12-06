use std::path::PathBuf;

use crate::error::{MuktiError, Result};
use crate::languages::{
    compile_step, effective_project_dir, exe_filename, find_ancestor_entry, PreparedEnv,
};

const MUKTI_GO_SDK: &str = r#"package mukti

import (
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
)

func InputRaw() string {
	p := os.Getenv("MUKTI_INPUT_FILE")
	if p == "" {
		return "null"
	}
	b, err := os.ReadFile(p)
	if err != nil {
		return "null"
	}
	return string(b)
}

func Input(dst any) error {
	return json.Unmarshal([]byte(InputRaw()), dst)
}

func EmitRaw(jsonStr string) error {
	p := os.Getenv("MUKTI_OUTPUT_FILE")
	if p == "" {
		return nil
	}
	return os.WriteFile(p, []byte(jsonStr), 0644)
}

func Emit(v any) error {
	b, err := json.Marshal(v)
	if err != nil {
		return err
	}
	return EmitRaw(string(b))
}

func Args() []string {
	raw := os.Getenv("MUKTI_ARGS_JSON")
	var out []string
	_ = json.Unmarshal([]byte(raw), &out)
	return out
}

func Env(key, fallback string) string {
	if v, ok := os.LookupEnv(key); ok {
		return v
	}
	return fallback
}

func Log(msg string) {
	fmt.Println("[Mukti]", msg)
}

func Exit(code int) {
	os.Exit(code)
}

func Call(script string, args ...string) (json.RawMessage, error) {
	bin := Env("MUKTI_BIN", "mksh")
	cli := []string{"run", "--json", "--quiet", script}
	if len(args) > 0 {
		cli = append(cli, "--")
		cli = append(cli, args...)
	}
	out, err := exec.Command(bin, cli...).CombinedOutput()
	if err != nil {
		return nil, fmt.Errorf("%v: %s", err, string(out))
	}
	var wrapper struct {
		FinalOutput json.RawMessage `json:"final_output"`
	}
	if jerr := json.Unmarshal(out, &wrapper); jerr != nil {
		return nil, jerr
	}
	return wrapper.FinalOutput, nil
}
"#;

pub fn compile(ctx: &PreparedEnv<'_>) -> Result<PathBuf> {
    let mod_dir = ctx.work_dir.join(format!("go_block_{}", ctx.block.index));
    std::fs::create_dir_all(&mod_dir)
        .map_err(|e| MuktiError::io("Failed to create Go build dir", e))?;

    let user_go_mod = effective_project_dir(ctx).and_then(|proj| find_ancestor_entry(&proj, "go.mod"));

    if let Some(go_mod_path) = user_go_mod {
        let raw_mod = std::fs::read_to_string(&go_mod_path)
            .map_err(|e| MuktiError::io("Failed reading project go.mod", e))?;
        let sdk_root = mod_dir.join("_mukti_sdk");
        std::fs::create_dir_all(sdk_root.join("mukti"))
            .map_err(|e| MuktiError::io("Failed creating Go SDK module", e))?;
        std::fs::write(sdk_root.join("go.mod"), "module mukti_block\n\ngo 1.21\n")
            .map_err(|e| MuktiError::io("Failed writing SDK go.mod", e))?;
        std::fs::write(sdk_root.join("mukti/mukti.go"), MUKTI_GO_SDK)
            .map_err(|e| MuktiError::io("Failed writing SDK mukti.go", e))?;

        let patched_mod = format!(
            "{raw_mod}\nrequire mukti_block v0.0.0\nreplace mukti_block => ./_mukti_sdk\n"
        );
        std::fs::write(mod_dir.join("go.mod"), patched_mod)
            .map_err(|e| MuktiError::io("Failed writing temporary go.mod", e))?;

        if let Some(parent) = go_mod_path.parent() {
            let go_sum = parent.join("go.sum");
            if go_sum.is_file() {
                let _ = std::fs::copy(&go_sum, mod_dir.join("go.sum"));
            }
        }
    } else {
        let sdk_dir = mod_dir.join("mukti");
        std::fs::create_dir_all(&sdk_dir)
            .map_err(|e| MuktiError::io("Failed to create Go SDK dir", e))?;
        std::fs::write(mod_dir.join("go.mod"), "module mukti_block\n\ngo 1.21\n")
            .map_err(|e| MuktiError::io("Failed to write go.mod", e))?;
        std::fs::write(sdk_dir.join("mukti.go"), MUKTI_GO_SDK)
            .map_err(|e| MuktiError::io("Failed to write Go mukti SDK", e))?;
    }

    let main_go = mod_dir.join("main.go");
    std::fs::write(&main_go, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write Go block", e))?;

    let bin_path = ctx
        .work_dir
        .join(exe_filename(&format!("block_{}_go", ctx.block.index)));
    let compile_args = vec![
        "build".to_string(),
        "-mod=mod".to_string(),
        "-o".to_string(),
        bin_path.to_string_lossy().into_owned(),
        "main.go".to_string(),
    ];
    compile_step(&ctx.runtime.executable, &compile_args, Some(&mod_dir), ctx)?;
    Ok(bin_path)
}
