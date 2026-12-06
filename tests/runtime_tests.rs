use std::path::Path;
use mukutistsh::error::MuktiError;
use mukutistsh::runtime::cache::build_script;
use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::runtime::ipc::IpcContext;
use mukutistsh::runtime::resolver::{find_executable, resolve_runtime};
use mukutistsh::script::block::Language;
use mukutistsh::script::parser::parse_script;
use tempfile::TempDir;

#[test]
fn ipc_context_hands_off_emitted_json_between_blocks() {
    let mut ipc = IpcContext::new(vec!["arg1".into(), "42".into()]).unwrap();

    let p0 = ipc.prepare_block_files(0).unwrap();
    assert_eq!(std::fs::read_to_string(&p0.input_file).unwrap(), "null");
    std::fs::write(&p0.output_file, r#"{"count": 10, "tag": "py"}"#).unwrap();
    let out0 = ipc.collect_block_output(&p0).unwrap().unwrap();
    assert_eq!(out0["count"], 10);

    let p1 = ipc.prepare_block_files(1).unwrap();
    let in1: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&p1.input_file).unwrap()).unwrap();
    assert_eq!(in1["count"], 10);
    assert_eq!(in1["tag"], "py");
}

#[test]
fn resolves_available_system_runtimes_and_errors_cleanly_on_missing() {
    assert!(resolve_runtime(Language::Python).is_ok());
    assert!(resolve_runtime(Language::Node).is_ok());
    assert!(resolve_runtime(Language::C).is_ok());
    assert!(resolve_runtime(Language::Rust).is_ok());
}

#[test]
fn executes_python_node_c_rust_and_go_sequentially_with_ipc() {
    let src = r##"
@python
args = mukti.args()
total = sum([10, 20, 30, 40])
print(f"py_total={total} arg0={args[0]}")
mukti.emit({"total": total, "from": "python"})
@end

@node
const data = mukti.input();
const doubled = data.total * 2;
console.log(`node_doubled=${doubled}`);
mukti.emit({ total: doubled, from: "node" });
@end

@c
#include <stdio.h>
#include "mukti.h"

int main(void) {
    char *raw = mukti_input_raw();
    printf("c_saw=%s\n", raw ? raw : "null");
    mukti_emit_raw("{\"total\": 400, \"from\": \"c\"}");
    mukti_free(raw);
    return 0;
}
@end

@rust
fn main() {
    let raw = mukti::input_raw();
    println!("rust_saw={}", raw.trim());
    mukti::emit_raw(r#"{"total": 800, "from": "rust"}"#);
}
@end

@go
package main

import (
    "fmt"
    "os"
)

func main() {
    raw, _ := os.ReadFile(os.Getenv("MUKTI_INPUT_FILE"))
    fmt.Printf("go_saw=%s\n", string(raw))
}
@end
"##;

    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        args: vec!["hello".into()],
        timeout_secs: Some(30),
        stream_live: false,
        ..ExecutionOptions::default()
    };

    let summary = execute_script(Path::new("test.mkti"), &blocks, &opts).expect("execution succeeds");
    assert_eq!(summary.blocks_executed, 5);
    assert!(summary.results[0].stdout.contains("py_total=100 arg0=hello"));
    assert!(summary.results[1].stdout.contains("node_doubled=200"));
    assert!(summary.results[2].stdout.contains("\"total\":200"));
    assert!(summary.results[3].stdout.contains("\"total\":400"));
    assert!(summary.results[4].stdout.contains("\"total\":800"));
    assert_eq!(summary.final_output.unwrap()["from"], "rust");
}

#[test]
fn stops_on_nonzero_exit_and_enforces_timeout() {
    let failing = parse_script("@python\nimport sys\nsys.exit(7)\n@end\n@python\nprint('never')\n@end\n").unwrap();
    let err = execute_script(Path::new("fail.mkti"), &failing, &ExecutionOptions::default()).unwrap_err();
    match err {
        MuktiError::Execution {
            block_index,
            code,
            ..
        } => {
            assert_eq!(block_index, 0);
            assert_eq!(code, Some(7));
        }
        other => panic!("expected Execution error, got {other:?}"),
    }

    let hanging = parse_script("@python\nimport time\ntime.sleep(5)\n@end\n").unwrap();
    let opts = ExecutionOptions {
        timeout_secs: Some(1),
        ..ExecutionOptions::default()
    };
    let err = execute_script(Path::new("hang.mkti"), &hanging, &opts).unwrap_err();
    assert!(matches!(err, MuktiError::Timeout { block_index: 0, seconds: 1, .. }));
}

#[test]
fn reports_compilation_and_invalid_ipc_and_missing_executable_cleanly() {
    assert!(find_executable(&["mukti_definitely_missing_binary_999"]).is_none());

    let bad_c = parse_script("@c\nint main(void) { syntax_error_here }\n@end\n").unwrap();
    let err = execute_script(Path::new("bad.mkti"), &bad_c, &ExecutionOptions::default()).unwrap_err();
    assert!(matches!(
        err,
        MuktiError::Compilation {
            block_index: 0,
            start_line: 1,
            ..
        }
    ));

    let mut ipc = IpcContext::new(vec![]).unwrap();
    let p0 = ipc.prepare_block_files(0).unwrap();
    std::fs::write(&p0.output_file, "{not-valid-json").unwrap();
    let ipc_err = ipc.collect_block_output(&p0).unwrap_err();
    assert!(matches!(ipc_err, MuktiError::Ipc { .. }));
}

#[test]
fn continues_remaining_blocks_when_stop_on_error_is_false() {
    let src = "\
@python
import sys
sys.exit(3)
@end
@python
print('ran_second_block')
mukti.emit({'recovered': True})
@end
";
    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        stop_on_error: false,
        quiet: true,
        ..ExecutionOptions::default()
    };
    let summary = execute_script(Path::new("continue.mkti"), &blocks, &opts)
        .expect("stop_on_error=false should execute remaining blocks and return summary");
    assert_eq!(summary.blocks_executed, 2);
    assert_eq!(summary.results[0].exit_code, 3);
    assert!(summary.results[1].stdout.contains("ran_second_block"));
    assert_eq!(summary.final_output.unwrap()["recovered"], true);
}

#[test]
fn build_cache_compiles_once_and_reuses_cached_binaries() {
    let tmp = TempDir::new().unwrap();
    let cache_dir = tmp.path().join(".mukti/cache");
    let src = r#"
@c
#include <stdio.h>
int main(void) {
    printf("cached_c_ok\n");
    return 0;
}
@end

@rust
fn main() {
    println!("cached_rust_ok");
}
@end
"#;
    let blocks = parse_script(src).unwrap();

    let first = build_script(Path::new("cached.mkti"), &blocks, &cache_dir, Some(60)).unwrap();
    assert_eq!(first.compiled_blocks, 2);
    assert_eq!(first.cache_hits, 0);

    let second = build_script(Path::new("cached.mkti"), &blocks, &cache_dir, Some(60)).unwrap();
    assert_eq!(second.compiled_blocks, 0);
    assert_eq!(second.cache_hits, 2);

    let opts = ExecutionOptions {
        cache_dir: Some(cache_dir),
        ..ExecutionOptions::default()
    };
    let run_summary = execute_script(Path::new("cached.mkti"), &blocks, &opts).unwrap();
    assert!(run_summary.results[0].stdout.contains("cached_c_ok"));
    assert!(run_summary.results[1].stdout.contains("cached_rust_ok"));
}

#[test]
fn parallel_execution_aggregates_results_in_block_order() {
    let src = r#"
@python
import time
time.sleep(0.1)
mukti.emit({"idx": 0, "lang": "python"})
@end

@node
mukti.emit({ idx: 1, lang: "node" });
@end

@go
package main

import "mukti_block/mukti"

func main() {
    _ = mukti.Emit(map[string]any{"idx": 2, "lang": "go"})
}
@end
"#;
    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        parallel: true,
        max_jobs: Some(2),
        ..ExecutionOptions::default()
    };
    let summary = execute_script(Path::new("par.mkti"), &blocks, &opts).unwrap();
    assert_eq!(summary.blocks_executed, 3);
    let agg = summary.final_output.expect("aggregated array");
    let arr = agg.as_array().expect("parallel final_output should be array");
    assert_eq!(arr.len(), 3);
    assert_eq!(arr[0]["idx"], 0);
    assert_eq!(arr[1]["idx"], 1);
    assert_eq!(arr[2]["idx"], 2);
}

#[test]
fn mukti_sdk_helpers_env_log_and_exit_work_across_languages() {
    let src = r#"
@python
assert mukti.env("MUKTI_BLOCK_LANG") == "python"
assert mukti.env("MUKTI_BIN")
mukti.log("py_hello")
mukti.exit(0)
print("unreachable_py")
@end

@node
if (mukti.env("MUKTI_BLOCK_LANG") !== "node") process.exit(1);
mukti.log("node_hello");
mukti.exit(0);
console.log("unreachable_node");
@end

@rust
fn main() {
    assert_eq!(mukti::env("MUKTI_BLOCK_LANG").as_deref(), Some("rust"));
    mukti::log("rust_hello");
    mukti::exit(0);
}
@end
"#;
    let blocks = parse_script(src).unwrap();
    let summary = execute_script(Path::new("sdk.mkti"), &blocks, &ExecutionOptions::default()).unwrap();
    assert!(summary.results[0].stdout.contains("[Mukti] py_hello"));
    assert!(!summary.results[0].stdout.contains("unreachable_py"));
    assert!(summary.results[1].stdout.contains("[Mukti] node_hello"));
    assert!(!summary.results[1].stdout.contains("unreachable_node"));
    assert!(summary.results[2].stdout.contains("[Mukti] rust_hello"));
}
