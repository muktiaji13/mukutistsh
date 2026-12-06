use mukutistsh::runtime::executor::{execute_script, ExecutionOptions};
use mukutistsh::script::block::Language;
use mukutistsh::script::parser::parse_script;
use tempfile::TempDir;

#[test]
fn parser_recognizes_all_new_languages_and_aliases() {
    let cases = [
        ("sh", Language::Shell),
        ("bash", Language::Shell),
        ("pwsh", Language::PowerShell),
        ("powershell", Language::PowerShell),
        ("ts", Language::TypeScript),
        ("typescript", Language::TypeScript),
        ("sql", Language::Sql),
        ("sqlite", Language::Sql),
        ("lua", Language::Lua),
        ("luajit", Language::Lua),
        ("cpp", Language::Cpp),
        ("c++", Language::Cpp),
        ("cxx", Language::Cpp),
        ("php", Language::Php),
    ];
    for (alias, expected) in cases {
        assert_eq!(
            Language::from_alias(alias),
            Some(expected),
            "failed alias {alias}"
        );
    }
}

#[test]
fn executes_sh_ts_sql_lua_and_cpp_pipeline_with_ipc() {
    let tmp = TempDir::new().unwrap();
    let proj = tmp.path();

    let src = r#"
@sh
mukti_log "shell starting"
mukti_emit '{"seed": 12, "user": "mukti"}'
@end

@ts
interface SeedInput { seed: number; user: string; }
const data = mukti.input() as SeedInput;
const nextVal: number = data.seed + 8;
mukti.emit({ user: data.user, score: nextVal });
@end

@sql
-- db: bot_state.db
CREATE TABLE IF NOT EXISTS scores (username TEXT, score INTEGER);
INSERT INTO scores (username, score)
SELECT json_extract(raw, '$.user'), json_extract(raw, '$.score') FROM _mukti_input;
SELECT username, score * 2 AS boosted FROM scores;
@end

@lua
local rows = mukti.input()
local first = rows[1]
mukti.log("lua got boosted=" .. tostring(first.boosted))
mukti.emit({ user = first.username, boosted = first.boosted + 5 })
@end

@cpp
// flags: -lm
#include <cmath>
#include <iostream>
#include "mukti.hpp"

int main() {
    std::string raw = mukti::input_raw();
    std::cout << "cpp_received=" << raw << "\n";
    int root = static_cast<int>(std::round(std::sqrt(2025.0)));
    mukti::emit_raw("{\"cpp_sqrt\": " + std::to_string(root) + ", \"prev\": " + raw + "}");
    return 0;
}
@end
"#;

    let blocks = parse_script(src).unwrap();
    let opts = ExecutionOptions {
        working_dir: Some(proj.to_path_buf()),
        ..ExecutionOptions::default()
    };

    let summary = execute_script(&proj.join("polyglot_v2.mkti"), &blocks, &opts)
        .expect("new languages pipeline should succeed");
    assert_eq!(summary.blocks_executed, 5);
    assert!(proj.join("bot_state.db").is_file());

    let out = summary.final_output.unwrap();
    assert_eq!(out["cpp_sqrt"], 45);
    assert_eq!(out["prev"]["user"], "mukti");
    assert_eq!(out["prev"]["boosted"], 45); // (12 + 8) * 2 + 5 = 45
}
