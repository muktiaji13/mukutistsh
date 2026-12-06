use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::script::parser::parse_script;
use tempfile::TempDir;

#[test]
fn node_and_ts_resolve_project_node_modules_esm_and_cjs() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    // Simulate an installed ESM npm package (like @whiskeysockets/baileys) inside node_modules
    let pkg_dir = proj.join("node_modules/@mockscope/wa-bot");
    std::fs::create_dir_all(&pkg_dir).unwrap();
    std::fs::write(
        pkg_dir.join("package.json"),
        r#"{"name":"@mockscope/wa-bot","version":"1.0.0","type":"module","main":"index.js"}"#,
    )
    .unwrap();
    std::fs::write(
        pkg_dir.join("index.js"),
        "export function formatJid(num) { return `${num}@s.whatsapp.net`; }\n",
    )
    .unwrap();

    let src = r#"
@node
import { formatJid } from "@mockscope/wa-bot";
mukti.emit({ jid: formatJid("62812345") });
@end

@ts
import { formatJid } from "@mockscope/wa-bot";
interface BotState { jid: string; verified: boolean; }
const prev = mukti.input() as { jid: string };
const out: BotState = { jid: prev.jid, verified: formatJid("0") === "0@s.whatsapp.net" };
mukti.emit(out);
@end
"#;
    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&proj.join("bot.mkti"), &blocks, &opts).unwrap();
    let final_out = summary.final_output.unwrap();
    assert_eq!(final_out["jid"], "62812345@s.whatsapp.net");
    assert_eq!(final_out["verified"], true);
}

#[test]
fn python_discovers_local_modules_and_venv_site_packages() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    // Local project Python module
    std::fs::write(
        proj.join("wa_helper.py"),
        "def make_reply(name):\n    return f'Halo {name} dari Python helper'\n",
    )
    .unwrap();

    let src = "\
@python
import wa_helper
mukti.emit({'msg': wa_helper.make_reply('Mukti')})
@end
";
    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&proj.join("main.mkti"), &blocks, &opts).unwrap();
    assert_eq!(
        summary.final_output.unwrap()["msg"],
        "Halo Mukti dari Python helper"
    );
}

#[test]
fn rust_supports_inline_cargo_deps_with_offline_local_crate() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    // Create a local Rust library crate so test runs 100% offline in sandbox
    let crate_dir = proj.join("math_ext");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        "[package]\nname = \"math_ext\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        crate_dir.join("src/lib.rs"),
        "pub fn triple(x: i64) -> i64 { x * 3 }\n",
    )
    .unwrap();

    let src = r#"
@rust
// cargo-deps: math_ext = { path = "__CRATE_PATH__" }
fn main() {
    let v = math_ext::triple(14);
    mukti::emit_raw(&format!("{{\"tripled\":{v}}}"));
}
@end
"#
    .replace(
        "__CRATE_PATH__",
        &crate_dir.display().to_string().replace('\\', "/"),
    );

    let blocks = parse_script(&src).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&proj.join("cargo_test.mkti"), &blocks, &opts).unwrap();
    assert_eq!(summary.final_output.unwrap()["tripled"], 42);
}

#[test]
fn node_mukti_call_invokes_other_language_scripts_without_custom_connector() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    // Sub-script in Python (e.g. a WhatsApp bot command handler written in Python)
    let py_feature = proj.join("calc_feature.mkti");
    std::fs::write(
        &py_feature,
        "@python\nnums = [int(x) for x in mukti.args()]\nmukti.emit({'sum': sum(nums)})\n@end\n",
    )
    .unwrap();

    // Note: in unit tests current_exe() is the test binary, so point MUKTI_BIN_OVERRIDE or build bin
    let mksh_exe = env!("CARGO_BIN_EXE_mksh");
    let node_orchestrator = format!(
        r#"
@node
process.env.MUKTI_BIN = {mksh_exe:?};
const res = await mukti.call("calc_feature.mkti", "15", "27");
mukti.emit({{ from_sub: res.sum }});
@end
"#
    );

    let blocks = parse_script(&node_orchestrator).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&proj.join("bot.mkti"), &blocks, &opts).unwrap();
    assert_eq!(summary.final_output.unwrap()["from_sub"], 42);
}

#[test]
fn go_inherits_project_go_mod_while_keeping_mukti_sdk() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    let ext_pkg = proj.join("extgreet");
    std::fs::create_dir_all(&ext_pkg).unwrap();
    std::fs::write(ext_pkg.join("go.mod"), "module example.com/extgreet\n\ngo 1.21\n").unwrap();
    std::fs::write(
        ext_pkg.join("greet.go"),
        "package extgreet\nfunc Banner(s string) string { return \"[WA] \" + s }\n",
    )
    .unwrap();

    std::fs::write(
        proj.join("go.mod"),
        format!(
            "module mybot\n\ngo 1.21\n\nrequire example.com/extgreet v0.0.0\nreplace example.com/extgreet => {}\n",
            ext_pkg.display()
        ),
    )
    .unwrap();

    let src = r#"
@go
package main

import (
	"example.com/extgreet"
	"mukti_block/mukti"
)

func main() {
	_ = mukti.Emit(map[string]any{"banner": extgreet.Banner("ready")})
}
@end
"#;
    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(&proj.join("go_dep.mkti"), &blocks, &opts).unwrap();
    assert_eq!(summary.final_output.unwrap()["banner"], "[WA] ready");
}
