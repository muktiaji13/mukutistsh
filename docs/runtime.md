# Runtime, Dependencies, Build Cache & JSON IPC

## External Dependencies per Language

- **Node.js (`@node`) & TypeScript (`@ts`)**: Automatically discovers and links `node_modules` from the project directory (both ESM `import` such as `@whiskeysockets/baileys` and CommonJS `require()`).
- **Python (`@python`)**: Automatically detects `$VIRTUAL_ENV`, `.venv/`, or `venv/` in the project hierarchy and adds the project directory to `sys.path`.
- **Rust (`@rust`)**: Compiles via fast `rustc` by default, or switches to Cargo automatically when top-of-block comments declare `// cargo-deps: serde_json = "1.0", regex = "1"`.
- **Go (`@go`)**: Automatically inherits the project's `go.mod` and `go.sum` while keeping `import "mukti_block/mukti"` available.
- **C (`@c`) & C++ (`@cpp`)**: Automatically links `-lm` on Unix and honors top-of-block compiler/linker flags (`// flags: -lsqlite3 -pthread`).
- **SQLite (`@sql`)**: Zero-daemon local SQLite execution; customize database file with `-- db: path/to/file.db` (defaults to `.mukti/data.db`), read previous block JSON from `_mukti_input(raw)`, and emit `SELECT` rows automatically as JSON.
- **Lua (`@lua`) & PHP (`@php`)**: Automatically adds project Lua paths / `lua_modules` and PHP Composer `vendor/autoload.php`.

## Cross-Script Orchestration Without Custom Connectors (`mukti.call`)

Long-running bots or servers (e.g. a WhatsApp bot using Baileys in `@node` or `@ts`) can invoke any `.mkti` script written in Python, Rust, C/C++, Go, Lua, or SQL directly:

```js
// Inside a @node or @ts handler:
const result = await mukti.call("src/features/ocr_python.mkti", imagePath);
```

## `mukti` SDK Reference

| Language | API |
|----------|-----|
| Python (`mukti`) | `mukti.input()`, `mukti.emit(v)`, `mukti.args()`, `mukti.env(k, def)`, `mukti.log(*a)`, `mukti.exit(c)`, `mukti.call(script, *args)` |
| Node / TS (`mukti`) | `mukti.input()`, `mukti.emit(v)`, `mukti.args()`, `mukti.env(k, def)`, `mukti.log(...a)`, `mukti.exit(c)`, `await mukti.call(script, ...args)`, `mukti.callSync(...)` |
| Shell (`@sh`) | `mukti_input`, `mukti_emit '<json>'`, `mukti_log "..."`, `mukti_call script.mkti arg1` |
| PowerShell (`@pwsh`) | `mukti_input`, `mukti_emit $val`, `mukti_log ...`, `mukti_call script.mkti ...` |
| SQLite (`@sql`) | `_mukti_input(raw)` temp table + automatic JSON array emission from `SELECT` |
| Lua (`mukti`) | `mukti.input()`, `mukti.emit(tbl)`, `mukti.args()`, `mukti.env(k, def)`, `mukti.log(...)`, `mukti.exit(c)`, `mukti.call(script, ...)` |
| PHP (`Mukti::*`) | `Mukti::input()`, `Mukti::emit($v)`, `Mukti::args()`, `Mukti::env($k, $d)`, `Mukti::log(...)`, `Mukti::exit($c)`, `Mukti::call($s, ...)` |
| C (`"mukti.h"`) | `mukti_input_raw()`, `mukti_emit_raw(json)`, `mukti_args_raw()`, `mukti_env(k)`, `mukti_log(msg)`, `mukti_exit(c)`, `mukti_free(p)` |
| C++ (`"mukti.hpp"`) | `mukti::input_raw()`, `mukti::emit_raw(s)`, `mukti::args_raw()`, `mukti::env(k, def)`, `mukti::log(s)`, `mukti::exit(c)` |
| Rust (`mukti::*`) | `mukti::input_raw()`, `mukti::emit_raw(s)`, `mukti::args_raw()`, `mukti::env(k)`, `mukti::log(s)`, `mukti::exit(c)`, `mukti::call_raw(s, args)` |
| Go (`"mukti_block/mukti"`) | `mukti.Input(&dst)`, `mukti.Emit(v)`, `mukti.Args()`, `mukti.Env(k, def)`, `mukti.Log(s)`, `mukti.Exit(c)`, `mukti.Call(s, args...)` |
