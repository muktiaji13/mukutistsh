use crate::error::{MuktiError, Result};
use crate::languages::{run_block_command, PreparedEnv};
use crate::runtime::process::ProcessOutput;

const PWSH_PRELUDE: &str = r#"function mukti_input {
    if ($env:MUKTI_INPUT_FILE -and (Test-Path $env:MUKTI_INPUT_FILE)) {
        $raw = Get-Content -Raw -Encoding UTF8 $env:MUKTI_INPUT_FILE
        if ($raw) { return ($raw | ConvertFrom-Json) }
    }
    return $null
}

function mukti_emit($Value) {
    if ($env:MUKTI_OUTPUT_FILE) {
        $json = ConvertTo-Json -InputObject $Value -Compress -Depth 16
        [System.IO.File]::WriteAllText($env:MUKTI_OUTPUT_FILE, $json)
    }
}

function mukti_log {
    Write-Output ("[Mukti] " + ($args -join " "))
}

function mukti_call([string]$ScriptPath, [Parameter(ValueFromRemainingArguments=$true)]$CallArgs) {
    $bin = if ($env:MUKTI_BIN) { $env:MUKTI_BIN } else { "mksh" }
    if ($CallArgs) {
        $out = & $bin run --json --quiet $ScriptPath -- @CallArgs
    } else {
        $out = & $bin run --json --quiet $ScriptPath
    }
    return (($out | ConvertFrom-Json).final_output)
}
"#;

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let script_path = ctx.work_dir.join(format!("block_{}.ps1", ctx.block.index));
    let combined = format!("{PWSH_PRELUDE}\n{}\n", ctx.block.code);
    std::fs::write(&script_path, combined)
        .map_err(|e| MuktiError::io("Failed to write PowerShell block", e))?;

    let args = vec![
        "-NoProfile".to_string(),
        "-NonInteractive".to_string(),
        "-File".to_string(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&ctx.runtime.executable, &args, Vec::new(), ctx)
}
