use std::process::Command;

use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::script::block::Language;
use mukutistsh::script::parser::parse_script;
use mukutistsh::utilities::bundler::{create_bundle_from_exe, extract_bundle_from_file};
use mukutistsh::utilities::deploy::generate_dockerfile;
use mukutistsh::utilities::dotenv::parse_dotenv;
use mukutistsh::utilities::watcher::snapshot_workspace_mtime;
use tempfile::TempDir;

#[test]
fn dotenv_parses_quotes_exports_comments_and_injects_into_blocks() {
    let raw = "\
# comment
API_TOKEN=\"secret_123\"
export BOT_PREFIX='!'
PORT=9090 # inline comment
";
    let pairs = parse_dotenv(raw);
    assert_eq!(
        pairs,
        vec![
            ("API_TOKEN".into(), "secret_123".into()),
            ("BOT_PREFIX".into(), "!".into()),
            ("PORT".into(), "9090".into()),
        ]
    );

    let tmp = TempDir::new().unwrap();
    std::fs::write(tmp.path().join(".env"), "WA_SESSION_NAME=mukti_bot\n").unwrap();

    let blocks =
        parse_script("@python\nmukti.emit({'sess': mukti.env('WA_SESSION_NAME')})\n@end\n")
            .unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(tmp.path().to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&tmp.path().join("bot.mkti"), &blocks, &opts).unwrap();
    assert_eq!(summary.final_output.unwrap()["sess"], "mukti_bot");
}

#[test]
fn standalone_bundler_creates_working_native_executable() {
    let tmp = TempDir::new().unwrap();
    let mksh_exe = std::path::Path::new(env!("CARGO_BIN_EXE_mksh"));
    let out_bin = tmp.path().join("hello-standalone");

    let script_src = "\
@python
args = mukti.args()
print('standalone_ok:' + (args[0] if args else 'none'))
@end
";

    create_bundle_from_exe(mksh_exe, "hello-standalone", script_src, &out_bin)
        .expect("bundle creation succeeds");

    let extracted = extract_bundle_from_file(&out_bin)
        .expect("read bundle")
        .expect("should detect embedded bundle");
    assert_eq!(extracted.app_name, "hello-standalone");

    // Execute the produced standalone native binary directly without `mksh run`!
    let run = Command::new(&out_bin).arg("ping123").output().unwrap();
    assert!(
        run.status.success(),
        "standalone stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("standalone_ok:ping123"));
}

#[test]
fn dockerfile_generator_tailors_packages_to_detected_languages() {
    let df = generate_dockerfile(
        "wa-bot",
        "src/main.mkti",
        &[Language::Node, Language::Python, Language::Sql],
    );
    assert!(df.contains("nodejs"));
    assert!(df.contains("python3"));
    assert!(df.contains("sqlite3"));
    assert!(!df.contains("golang"));
    assert!(df.contains("CMD [\"mksh\", \"run\"]"));
}

#[test]
fn watcher_snapshot_detects_file_modifications() {
    let tmp = TempDir::new().unwrap();
    let script = tmp.path().join("main.mkti");
    std::fs::write(&script, "@python\nprint(1)\n@end\n").unwrap();

    let snap1 = snapshot_workspace_mtime(tmp.path()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&script, "@python\nprint(2)\n@end\n").unwrap();
    let snap2 = snapshot_workspace_mtime(tmp.path()).unwrap();

    assert_ne!(snap1, snap2);
}

#[test]
fn omni_app_ten_language_pipeline_and_cli_bundle_work() {
    let mksh_exe = env!("CARGO_BIN_EXE_mksh");
    let omni_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/omni-app");
    let tmp = TempDir::new().unwrap();
    let bundled_app = tmp.path().join("omnivault-bin");

    // 0. Verify `mksh build` works when mukti.json sets `timeout_secs: 0`
    let build_out = Command::new(mksh_exe)
        .arg("build")
        .current_dir(&omni_dir)
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );

    // 1. Bundle omni-app via `mksh bundle`
    let b_out = Command::new(mksh_exe)
        .args(["bundle", "-o", bundled_app.to_str().unwrap()])
        .current_dir(&omni_dir)
        .output()
        .unwrap();
    assert!(
        b_out.status.success(),
        "bundle stderr: {}",
        String::from_utf8_lossy(&b_out.stderr)
    );
    assert!(bundled_app.is_file());

    // 2. Run the 10-language pipeline via `mksh run --json --quiet`
    let run_out = Command::new(mksh_exe)
        .args(["run", "--json", "--quiet"])
        .current_dir(&omni_dir)
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "omni-app stderr: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let summary: serde_json::Value = serde_json::from_slice(&run_out.stdout).unwrap();
    assert_eq!(summary["blocks_executed"], 10);
    let verdict = summary["final_output"]["verdict"].as_str().unwrap_or("");
    assert!(
        matches!(verdict, "OPTIMAL" | "HIGH_LOAD"),
        "unexpected verdict: {verdict}"
    );
    assert_eq!(
        summary["final_output"]["latest"]["app_title"],
        "OmniVault Polyglot Studio"
    );
    assert!(omni_dir.join("dist/index.html").is_file());

    // Cleanup generated test artifacts inside examples/omni-app
    let _ = std::fs::remove_dir_all(omni_dir.join("dist"));
    let _ = std::fs::remove_dir_all(omni_dir.join(".mukti"));
}

#[test]
fn precompiled_bundle_runs_on_target_without_any_compilers_in_path() {
    let mksh_exe = env!("CARGO_BIN_EXE_mksh");
    let tmp = TempDir::new().unwrap();
    let script = tmp.path().join("native_app.mkti");
    let out_bin = tmp.path().join("native-os-tool");

    std::fs::write(
        &script,
        r#"
@c
#include <stdio.h>
#include "mukti.h"
int main(void) {
    printf("c_precompiled_ok\n");
    mukti_emit_raw("{\"step\": 21}");
    return 0;
}
@end

@rust
fn main() {
    let prev = mukti::input_raw();
    println!("rust_precompiled_saw={}", prev.trim());
}
@end
"#,
    )
    .unwrap();

    // Build with --precompile on the dev host
    let bundle_out = Command::new(mksh_exe)
        .args([
            "bundle",
            "--precompile",
            script.to_str().unwrap(),
            "-o",
            out_bin.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        bundle_out.status.success(),
        "bundle --precompile failed: {}",
        String::from_utf8_lossy(&bundle_out.stderr)
    );

    // Simulate a minimal target Custom OS with NO gcc/rustc in PATH!
    let empty_bin_dir = tmp.path().join("empty_bin");
    std::fs::create_dir_all(&empty_bin_dir).unwrap();

    let run = Command::new(&out_bin)
        .current_dir(tmp.path())
        .env("PATH", &empty_bin_dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "precompiled run failed without compilers: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("c_precompiled_ok"));
    assert!(stdout.contains("rust_precompiled_saw={\"step\":21}"));
}
