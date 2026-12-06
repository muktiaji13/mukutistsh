# `.mkti` Script Syntax

## Block Delimiters

Every language block opens with `@<language>` on its own line and closes with `@end` on its own line:

```text
# Outside-block comments start with '#' or '//'

@sh
mukti_emit '{"user": "mukti", "points": 25}'
@end

@sql
-- db: app.db
CREATE TABLE IF NOT EXISTS users (name TEXT, pts INTEGER);
INSERT INTO users VALUES (
  (SELECT json_extract(raw, '$.user') FROM _mukti_input),
  (SELECT json_extract(raw, '$.points') FROM _mukti_input)
);
SELECT name, SUM(pts) AS total FROM users GROUP BY name;
@end

@ts
const rows = mukti.input() as Array<{ name: string; total: number }>;
mukti.log("Total points:", rows[0].total);
@end
```

## Supported Languages & Aliases (13 Languages)

| Canonical | Accepted Aliases | Mode |
|-----------|------------------|------|
| `python`  | `py` | Interpreter (auto `.venv` / `venv` discovery) |
| `node`    | `js`, `javascript`, `nodejs` | JS Runtime (auto CJS/ESM + `node_modules`) |
| `ts`      | `typescript` | TypeScript (`bun` / `tsx` / Node native type-stripping) |
| `sh`      | `bash`, `shell` | POSIX / Bash Shell |
| `pwsh`    | `powershell`, `ps1` | PowerShell |
| `sql`     | `sqlite`, `sqlite3` | Embedded SQLite (`-json` auto IPC + `_mukti_input`) |
| `lua`     | `luajit` | Lua / LuaJIT (built-in pure-Lua JSON codec) |
| `php`     | — | PHP CLI (auto Composer `vendor/autoload.php`) |
| `c`       | — | Compiled C11 (`gcc` / `clang` / `cc` + `// flags:`) |
| `cpp`     | `c++`, `cxx` | Compiled C++20 (`g++` / `clang++` / `c++` + `mukti.hpp`) |
| `rust`    | `rs` | Compiled (`rustc` fast path or `// cargo-deps:` Cargo crates) |
| `go`      | `golang` | Compiled (`go build` + project `go.mod`/`go.sum`) |
| `nim`     | — | Compiled (`nim c`) |

## Importing MukutistSh Packages

```text
@import math-tools
```
