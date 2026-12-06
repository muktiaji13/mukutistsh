use crate::error::{MuktiError, Result};
use crate::languages::{run_block_command, PreparedEnv};
use crate::runtime::process::ProcessOutput;

const PHP_RUNNER: &str = r#"<?php
$projDir = getenv('MUKTI_PROJECT_DIR');
if ($projDir && file_exists($projDir . '/vendor/autoload.php')) {
    require_once $projDir . '/vendor/autoload.php';
}

final class Mukti {
    public static function input(): mixed {
        $p = getenv('MUKTI_INPUT_FILE');
        if (!$p || !file_exists($p)) return null;
        $raw = trim((string)file_get_contents($p));
        return $raw !== '' ? json_decode($raw, true) : null;
    }

    public static function emit(mixed $value): void {
        $p = getenv('MUKTI_OUTPUT_FILE');
        if (!$p) return;
        file_put_contents($p, json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE));
    }

    public static function args(): array {
        $raw = getenv('MUKTI_ARGS_JSON') ?: '[]';
        return json_decode($raw, true) ?? [];
    }

    public static function env(string $key, mixed $default = null): mixed {
        $val = getenv($key);
        return $val === false ? $default : $val;
    }

    public static function log(mixed ...$parts): void {
        echo "[Mukti] " . implode(' ', array_map('strval', $parts)) . PHP_EOL;
    }

    public static function exit(int $code = 0): never {
        exit($code);
    }

    public static function call(string $scriptPath, mixed ...$callArgs): mixed {
        $bin = getenv('MUKTI_BIN') ?: 'mksh';
        $cmd = array_merge([$bin, 'run', '--json', '--quiet', $scriptPath], count($callArgs) ? ['--'] : []);
        foreach ($callArgs as $a) {
            $cmd[] = is_string($a) ? $a : json_encode($a);
        }
        $escaped = implode(' ', array_map('escapeshellarg', $cmd));
        $out = shell_exec($escaped);
        $decoded = $out ? json_decode($out, true) : null;
        return $decoded['final_output'] ?? null;
    }
}

require $argv[1];
"#;

pub fn run(ctx: &PreparedEnv<'_>) -> Result<ProcessOutput> {
    let runner_path = ctx.work_dir.join("mukti_php_runner.php");
    if !runner_path.exists() {
        std::fs::write(&runner_path, PHP_RUNNER)
            .map_err(|e| MuktiError::io("Failed writing PHP runner", e))?;
    }

    let script_path = ctx.work_dir.join(format!("block_{}.php", ctx.block.index));
    let trimmed = ctx.block.code.trim_start();
    let content = if trimmed.starts_with("<?") {
        ctx.block.code.clone()
    } else {
        format!("<?php\n{}", ctx.block.code)
    };
    std::fs::write(&script_path, content)
        .map_err(|e| MuktiError::io("Failed writing PHP block", e))?;

    let args = vec![
        runner_path.to_string_lossy().into_owned(),
        script_path.to_string_lossy().into_owned(),
    ];
    run_block_command(&ctx.runtime.executable, &args, Vec::new(), ctx)
}
