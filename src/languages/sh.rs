use crate::error::{MuktiError, Result};
use crate::languages::{run_block_command, PreparedEnv};
use crate::runtime::process::ProcessOutput;

const SH_PRELUDE: &str = r#"mukti_input() {
  if [ -n "$MUKTI_INPUT_FILE" ] && [ -f "$MUKTI_INPUT_FILE" ]; then
    cat "$MUKTI_INPUT_FILE"
  else
    printf 'null'
  fi
}

mukti_emit() {
  if [ -n "$MUKTI_OUTPUT_FILE" ]; then
    printf '%s' "$1" > "$MUKTI_OUTPUT_FILE"
  fi
}

mukti_log() {
  printf '[Mukti] %s\n' "$*"
}

mukti_call() {
  _mukti_target="$1"
  shift
  if [ "$#" -gt 0 ]; then
    "${MUKTI_BIN:-mksh}" run --json --quiet "$_mukti_target" -- "$@"
  else
    "${MUKTI_BIN:-mksh}" run --json --quiet "$_mukti_target"
  fi
}
"#;

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let prelude_path = ctx.work_dir.join("mukti_prelude.sh");
    if !prelude_path.exists() {
        std::fs::write(&prelude_path, SH_PRELUDE)
            .map_err(|e| MuktiError::io("Failed to write Shell prelude", e))?;
    }

    let script_path = ctx.work_dir.join(format!("block_{}.sh", ctx.block.index));
    let combined = format!(
        ". {:?}\n{}\n",
        prelude_path.to_string_lossy(),
        ctx.block.code
    );
    std::fs::write(&script_path, combined)
        .map_err(|e| MuktiError::io("Failed to write Shell block", e))?;

    let args = vec![script_path.to_string_lossy().into_owned()];
    run_block_command(&ctx.runtime.executable, &args, Vec::new(), ctx)
}
