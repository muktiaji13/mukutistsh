# MukutistSh (`mukutistsh` / `mksh`)

Native Rust CLI toolkit combining **13-language** `.mkti` script orchestration, native per-language dependency support, content-addressed build caching, JSON IPC, package/plugin management, and built-in system/file/image utilities.

## Highlights

- **13 Supported Languages**: `@python`, `@node`, `@ts` (TypeScript), `@sh` (Bash/POSIX), `@pwsh` (PowerShell), `@sql` (embedded SQLite), `@lua` (Lua/LuaJIT), `@php`, `@c`, `@cpp` (C++20), `@rust`, `@go`, and `@nim`.
- **Native Ecosystem Dependencies**: Works directly with `node_modules` (ESM & CJS, e.g. Baileys), Python `.venv`, Rust `// cargo-deps:`, Go `go.mod`, C/C++ linker flags (`// flags:`), Lua modules, and PHP Composer `vendor/autoload.php`.
- **Zero-Connector Cross-Language Calls**: Call any `.mkti` feature script from long-running bots or servers in one line via `await mukti.call("feature.mkti", arg1)` (Node/TS, Python, Go, Rust, Lua, PHP, Shell).
- **Content-addressed Build Cache**: `mksh build` pre-compiles C, C++, Rust, Go, and Nim blocks into `.mukti/cache` by SHA-256 hash.
- **App Bundler, Hot-Reload & Cloud Deploy**:
  - `mksh bundle [--precompile] -o my-app` — packages any `.mkti` project (including `@import`s and optionally pre-compiled C/C++/Rust/Go native binaries so zero compilers are needed on target OS) into a **standalone native executable** (`./my-app` / `my-app.exe`).
  - `mksh dockerfile` — generates a minimal production `Dockerfile` installing only the runtimes your script actually uses.
  - `mksh watch` — live file watcher that automatically re-runs on save.
  - Automatic `.env` loading + `--env-file <path>`.
- **Package Manager & Plugins**: Install from local folders, `.zip` archives, `github:owner/repo`, or Git URLs with `mukti.lock` integrity hashes (`add`, `remove`, `install`, `update`, `list`, `search`, `info`, `plugin`).
- **Zero-dependency Native Utilities**:
  - Archive: `compress`, `extract` (Zip Slip protected)
  - Image: `image compress`, `image resize`, `image info` (PNG, JPEG, WebP, BMP, GIF)
  - Data & Files: `hash` (`sha256`, `sha512`), `json format`, `json validate`, `file analyze`
  - System: `system info`, `system process`

## Quick Start

```bash
cargo build --release --offline

./target/release/mksh -v
./target/release/mksh system info
./target/release/mksh build examples/multi-language.mkti
./target/release/mksh run examples/multi-language.mkti
```

## Showcase Projects

- [examples/telegram-bot](examples/telegram-bot) — **OmniTeleBot**: full-featured **10-language Telegram Bot + Local Web Chat Simulator** using real external dependencies (`grammy` + `qrcode` in `@ts`, `Pillow` + `psutil` in `@python`, `serde` + `sha2` Cargo crates in `@rust`, `github.com/google/uuid` in `@go`, C11 fractals, C++20 number theory, SQLite XP/Notes DB, LuaJIT RPG/Gacha, Node SVG charts, and Bash `.zip` backups).
- [examples/omni-app](examples/omni-app) — **OmniVault**: unified **10-language** system auditor, SQLite vault, and installable PWA, bundleable into a standalone binary (`mksh bundle`).
- [examples/polyglot-web](examples/polyglot-web) — **Polyglot Web Lab**: interactive web studio with live endpoints for each language.

## Documentation

- [Design Blueprint](design.md)
- [Architecture](docs/architecture.md)
- [Script Syntax (13 Languages)](docs/syntax.md)
- [Runtime, Dependencies & IPC](docs/runtime.md)
- [Package & Plugin System](docs/package-system.md)
- [Roadmap Status](docs/roadmap.md)
