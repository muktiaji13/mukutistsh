use std::process::Command;
use tempfile::TempDir;

fn mukutistsh_bin() -> &'static str {
    env!("CARGO_BIN_EXE_mukutistsh")
}

fn mksh_bin() -> &'static str {
    env!("CARGO_BIN_EXE_mksh")
}

#[test]
fn both_binaries_report_version_and_help() {
    for bin in [mukutistsh_bin(), mksh_bin()] {
        for flag in ["version", "--version", "-V", "-v"] {
            let out = Command::new(bin).arg(flag).output().unwrap();
            assert!(out.status.success(), "{flag} failed for {bin}");
            let stdout = String::from_utf8_lossy(&out.stdout);
            assert!(stdout.contains("0.1.0"));
        }

        let help = Command::new(bin).arg("--help").output().unwrap();
        assert!(help.status.success(), "help failed for {bin}");
    }
}

#[test]
fn cli_init_check_run_script_and_clean_workflow() {
    let tmp = TempDir::new().unwrap();
    let proj_dir = tmp.path().join("demo");

    let init_out = Command::new(mksh_bin())
        .args(["init", proj_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        init_out.status.success(),
        "init stderr: {}",
        String::from_utf8_lossy(&init_out.stderr)
    );
    assert!(proj_dir.join("mukti.json").is_file());
    assert!(proj_dir.join("src/main.mkti").is_file());

    let check_out = Command::new(mksh_bin())
        .arg("check")
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(
        check_out.status.success(),
        "check stderr: {}",
        String::from_utf8_lossy(&check_out.stderr)
    );

    let run_out = Command::new(mksh_bin())
        .args(["run", "--", "cli-arg"])
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(
        run_out.status.success(),
        "run stderr: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    let run_stdout = String::from_utf8_lossy(&run_out.stdout);
    assert!(run_stdout.contains("[Mukti] Script completed"));

    let script_out = Command::new(mksh_bin())
        .args(["script", "start"])
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(script_out.status.success());

    std::fs::create_dir_all(proj_dir.join(".mukti/tmp")).unwrap();
    let clean_out = Command::new(mksh_bin())
        .arg("clean")
        .current_dir(&proj_dir)
        .output()
        .unwrap();
    assert!(clean_out.status.success());
    assert!(!proj_dir.join(".mukti").exists());
}

#[test]
fn cli_utilities_compress_extract_hash_json_and_system_info() {
    let tmp = TempDir::new().unwrap();
    let sample = tmp.path().join("note.txt");
    std::fs::write(&sample, b"abc").unwrap();

    let hash_out = Command::new(mksh_bin())
        .args(["hash", sample.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(hash_out.status.success());
    assert!(String::from_utf8_lossy(&hash_out.stdout)
        .contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));

    let archive = tmp.path().join("note.zip");
    let comp_out = Command::new(mksh_bin())
        .args([
            "compress",
            sample.to_str().unwrap(),
            "-o",
            archive.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(comp_out.status.success());
    assert!(archive.is_file());

    let extract_dir = tmp.path().join("out");
    let ext_out = Command::new(mksh_bin())
        .args([
            "extract",
            archive.to_str().unwrap(),
            "-o",
            extract_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ext_out.status.success());
    assert_eq!(
        std::fs::read_to_string(extract_dir.join("note.txt")).unwrap(),
        "abc"
    );

    let json_file = tmp.path().join("data.json");
    std::fs::write(&json_file, r#"{"hello":"world"}"#).unwrap();
    let val_out = Command::new(mksh_bin())
        .args(["json", "validate", json_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(val_out.status.success());

    let fmt_out = Command::new(mksh_bin())
        .args(["json", "format", json_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(fmt_out.status.success());
    assert!(String::from_utf8_lossy(&fmt_out.stdout).contains("\n"));

    let sys_out = Command::new(mksh_bin())
        .args(["system", "info"])
        .output()
        .unwrap();
    assert!(sys_out.status.success());
    let sys_stdout = String::from_utf8_lossy(&sys_out.stdout);
    assert!(sys_stdout.contains("OS:"));
    assert!(sys_stdout.contains("Python"));

    let proc_out = Command::new(mksh_bin())
        .args(["system", "process", "--limit", "5"])
        .output()
        .unwrap();
    assert!(proc_out.status.success());

    let analyze_out = Command::new(mksh_bin())
        .args(["file", "analyze", archive.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(analyze_out.status.success());
    assert!(String::from_utf8_lossy(&analyze_out.stdout).contains("Entries:"));

    let img_path = tmp.path().join("dot.png");
    image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255]))
        .save(&img_path)
        .unwrap();
    let resized_path = tmp.path().join("dot_small.png");
    let img_out = Command::new(mksh_bin())
        .args([
            "image",
            "resize",
            img_path.to_str().unwrap(),
            "--width",
            "20",
            "-o",
            resized_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(img_out.status.success());
    assert!(resized_path.is_file());
}

#[test]
fn cli_build_package_and_plugin_commands_work_end_to_end() {
    let tmp = TempDir::new().unwrap();
    let mukti_home = tmp.path().join("mukti_home");
    let proj_dir = tmp.path().join("pkg_proj");

    assert!(Command::new(mksh_bin())
        .args(["init", proj_dir.to_str().unwrap()])
        .env("MUKTI_HOME", &mukti_home)
        .output()
        .unwrap()
        .status
        .success());

    // Write a compiled C block into main.mkti and run `mksh build`
    std::fs::write(
        proj_dir.join("src/main.mkti"),
        "@c\n#include <stdio.h>\nint main(void) { printf(\"built_ok\\n\"); return 0; }\n@end\n",
    )
    .unwrap();

    let build_out = Command::new(mksh_bin())
        .arg("build")
        .current_dir(&proj_dir)
        .env("MUKTI_HOME", &mukti_home)
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    assert!(proj_dir.join(".mukti/cache").is_dir());

    // Create a local package and add/run it as a plugin
    let pkg_dir = tmp.path().join("hello-pkg");
    std::fs::create_dir_all(pkg_dir.join("src")).unwrap();
    std::fs::write(
        pkg_dir.join("package.json"),
        r#"{
  "name": "hello-pkg",
  "version": "0.2.0",
  "description": "Greeting plugin",
  "author": "Mukutist",
  "license": "MIT",
  "main": "src/main.mkti",
  "dependencies": {},
  "runtime": { "python": true }
}"#,
    )
    .unwrap();
    std::fs::write(
        pkg_dir.join("src/main.mkti"),
        "@python\nprint('plugin_hello_executed')\n@end\n",
    )
    .unwrap();

    assert!(Command::new(mksh_bin())
        .args(["add", pkg_dir.to_str().unwrap()])
        .current_dir(&proj_dir)
        .env("MUKTI_HOME", &mukti_home)
        .output()
        .unwrap()
        .status
        .success());

    let list_out = Command::new(mksh_bin())
        .arg("list")
        .current_dir(&proj_dir)
        .env("MUKTI_HOME", &mukti_home)
        .output()
        .unwrap();
    assert!(list_out.status.success());
    assert!(String::from_utf8_lossy(&list_out.stdout).contains("hello-pkg"));

    let plugin_out = Command::new(mksh_bin())
        .args(["plugin", "run", "hello-pkg"])
        .current_dir(&proj_dir)
        .env("MUKTI_HOME", &mukti_home)
        .output()
        .unwrap();
    assert!(plugin_out.status.success());
    assert!(String::from_utf8_lossy(&plugin_out.stdout).contains("plugin_hello_executed"));
}

#[test]
fn polyglot_web_showcase_validates_and_runs_all_language_tasks() {
    let web_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/polyglot-web");

    // 1. Validate main.mkti (includes @import lab-seed + C + Rust + Node + Go)
    let check_out = Command::new(mksh_bin())
        .arg("check")
        .current_dir(&web_dir)
        .output()
        .unwrap();
    assert!(
        check_out.status.success(),
        "check stderr: {}",
        String::from_utf8_lossy(&check_out.stderr)
    );

    // 2. Run main.mkti in --smoke mode (verifies full 5-language boot IPC chain)
    let smoke_out = Command::new(mksh_bin())
        .args(["run", "--json", "--quiet", "--", "--smoke"])
        .current_dir(&web_dir)
        .output()
        .unwrap();
    assert!(
        smoke_out.status.success(),
        "smoke stderr: {}",
        String::from_utf8_lossy(&smoke_out.stderr)
    );
    let smoke_json: serde_json::Value = serde_json::from_slice(&smoke_out.stdout).unwrap();
    assert_eq!(smoke_json["blocks_executed"], 5);
    assert_eq!(smoke_json["final_output"]["rust"]["primes_found"], 5133);

    // 3. Verify each specialized task script produces valid structured JSON
    for (task, expected_lang) in [
        ("src/tasks/python_stats.mkti", "Python"),
        ("src/tasks/c_fractal.mkti", "C"),
        ("src/tasks/rust_sieve.mkti", "Rust"),
        ("src/tasks/node_render.mkti", "Node.js"),
    ] {
        let out = Command::new(mksh_bin())
            .args(["run", "--json", "--quiet", task])
            .current_dir(&web_dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{task} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(parsed["final_output"]["language"], expected_lang);
    }

    // Clean local build cache inside examples/polyglot-web after test
    let _ = Command::new(mksh_bin())
        .arg("clean")
        .current_dir(&web_dir)
        .output();
}
