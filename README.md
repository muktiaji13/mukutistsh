# MukutistSh (`mukutistsh` / `mksh`)

**Multi-Language Scripting Orchestrator & Universal Native CLI Toolkit** written in Rust.

Write **one `.mkti` script** combining **Python, Node.js, TypeScript, C, C++, Rust, Go, SQLite, Lua, Shell, PowerShell, PHP, and Nim** — pass structured JSON between languages seamlessly, use each language's real ecosystem dependencies (`npm`, `.venv`, `Cargo`, `go.mod`), and even compile your multi-language script into a **single standalone native executable** (`mksh bundle --precompile`).

- **Zero background daemon** (`0 MB` idle RAM, ~`3 ms` CLI startup, `3.3 MB` binary).
- **Lazy runtime discovery** — only loads the languages your script actually uses.
- **Built-in native utilities** — ZIP compress/extract, PNG/JPEG/WebP image resize & optimize, SHA-256/512, JSON formatter, file analyzer, and process/system monitor without external runtimes.

---

## 1. Installation

### Option A — Quick 1-Line Install (Linux, Termux Android, macOS)
```bash
curl -fsSL https://raw.githubusercontent.com/muktiaji13/mukutistsh/main/install.sh | sh
```

### Option B — Install via Cargo (Linux, Windows, macOS, Termux)
```bash
# Directly from Git (or `cargo install mukutistsh` once published on crates.io)
cargo install --git https://github.com/muktiaji13/mukutistsh.git
```

### Option C — Build Manually from Local Clone
```bash
git clone https://github.com/muktiaji13/mukutistsh.git
cd mukutistsh
cargo install --path .
```

Verify installation:
```bash
mksh -v
mksh system info
```

---

## 2. Step-by-Step Guide: Build Your First Program

### Step 1: Create a New Project
```bash
mksh init my-app
cd my-app
```
This creates:
- `mukti.json` — project manifest (entry script, settings, script aliases, package dependencies).
- `src/main.mkti` — your multi-language entry script.

### Step 2: Write Multi-Language Blocks (`src/main.mkti`)
Every block starts with `@<language>` on its own line and ends with `@end` on its own line. Use `mukti.emit(...)` to send JSON data to the next block and `mukti.input()` to read the previous block's output:

```text
# 1. Fetch or prepare data in Bash
@sh
mukti_log "Starting pipeline..."
mukti_emit '{"numbers": [10, 20, 30, 40], "author": "mukti"}'
@end

# 2. Process statistics in Python
@python
data = mukti.input()
total = sum(data["numbers"])
print(f"Python calculated sum = {total}")
mukti.emit({"author": data["author"], "total": total})
@end

# 3. Store & query in zero-daemon local SQLite (.mukti/data.db)
@sql
CREATE TABLE IF NOT EXISTS reports (author TEXT, total INTEGER);
INSERT INTO reports (author, total)
SELECT json_extract(raw, '$.author'), json_extract(raw, '$.total') FROM _mukti_input;
SELECT author, SUM(total) AS grand_total, COUNT(*) AS runs FROM reports GROUP BY author;
@end

# 4. Format final output in TypeScript
@ts
const rows = mukti.input() as Array<{ author: string; grand_total: number; runs: number }>;
console.log(`User ${rows[0].author} -> Grand Total: ${rows[0].grand_total} (${rows[0].runs} run(s))`);
@end
```

### Step 3: Check & Run!
```bash
# Validate syntax and verify required runtimes exist on your machine
mksh check

# Run the project (pass CLI arguments after `--` if needed)
mksh run -- arg1 arg2

# Live auto-reload whenever you save changes
mksh watch
```

---

## 3. Calling Feature Scripts Across Languages (`mukti.call`)

Building a **Telegram Bot (`grammY`)**, **WhatsApp Bot (`Baileys`)**, or **Web Backend**? You do **not** need REST APIs, Redis, or gRPC connectors to use other languages. Any block can call another `.mkti` file directly in **one line**:

```ts
@ts
import { Bot } from "grammy";

const bot = new Bot(mukti.env("TELEGRAM_BOT_TOKEN")!);

bot.command("hash", async (ctx) => {
  // Calls a Rust script and receives its `mukti.emit(...)` JSON directly!
  const res = await mukti.call("src/features/hash_rust.mkti", ctx.match);
  await ctx.reply(`SHA-256: ${res.sha256}`);
});

await bot.start();
@end
```

`mukti.call(scriptPath, ...args)` is built into **Node.js, TypeScript, Python, Go, Rust, Lua, PHP, Shell, and PowerShell**.

---

## 4. Using External Ecosystem Dependencies

Each language automatically connects to its native package manager inside your project folder:

- **Node.js (`@node`) & TypeScript (`@ts`)**: Run `npm install grammy` (or `@whiskeysockets/baileys`, `qrcode`, etc.). Both ESM `import` and CommonJS `require()` resolve `node_modules` automatically.
- **Python (`@python`)**: Create a virtualenv (`python3 -m venv .venv && .venv/bin/pip install pillow psutil`). `mksh` detects `.venv/` automatically without manual activation!
- **Rust (`@rust`)**: Add Cargo crates via a top-of-block comment:
  ```rust
  @rust
  // cargo-deps: serde = { version = "1.0", features = ["derive"] }, serde_json = "1.0", sha2 = "0.10"
  use sha2::{Digest, Sha256};
  fn main() {
      let hash = Sha256::digest(b"hello");
      mukti::emit_raw(&format!("{{\"hash\":\"{:x}\"}}", hash));
  }
  @end
  ```
- **Go (`@go`)**: Run `go mod init myapp && go get github.com/google/uuid`. `@go` inherits your `go.mod` & `go.sum` automatically while keeping `import "mukti_block/mukti"` available.
- **C (`@c`) & C++ (`@cpp`)**: Pass compiler/linker flags at the top of the block:
  ```c
  @c
  // flags: -lsqlite3 -pthread
  ```
- **SQLite (`@sql`)**: Set a custom database file with `-- db: my_bot.db` at the top of the block (defaults to `.mukti/data.db`).
- **Environment Secrets (`.env`)**: Place API keys or tokens in `.env` — `mksh` loads them automatically into `mukti.env("KEY")` across all languages.

---

## 5. Compile Into a Standalone App & Deploy

### Create a Standalone Native Binary (`mksh bundle`)
Turn your `.mkti` project (including all `@import` packages) into a single executable binary:

```bash
# Standard bundle (~3.3 MB)
mksh bundle src/main.mkti -o ./my-app

# Custom OS / Production mode: pre-compiles C/C++/Rust/Go blocks inside the binary
# so the target machine does NOT need gcc, g++, rustc, or go installed!
mksh bundle --precompile src/main.mkti -o ./my-app

./my-app
```

### Generate a Minimal Production `Dockerfile`
```bash
# Detects only the languages used in your script and writes a tailored Dockerfile
mksh dockerfile
```

---

## 6. Supported Languages (13 Total)

| Tag | Aliases | Execution Mode | Built-in SDK |
|-----|---------|----------------|--------------|
| `@python` | `@py` | Interpreter (`.venv` aware) | `mukti.input()`, `emit()`, `args()`, `env()`, `log()`, `exit()`, `call()` |
| `@node` | `@js`, `@javascript` | Node.js (auto CJS / ESM) | `mukti.input()`, `emit()`, `args()`, `env()`, `log()`, `exit()`, `await mukti.call()` |
| `@ts` | `@typescript` | `bun` / `tsx` / Node native TS | Same as `@node` |
| `@sh` | `@bash`, `@shell` | Bash / POSIX `sh` | `mukti_input`, `mukti_emit`, `mukti_log`, `mukti_call` |
| `@pwsh` | `@powershell`, `@ps1` | PowerShell | `mukti_input`, `mukti_emit`, `mukti_log`, `mukti_call` |
| `@sql` | `@sqlite`, `@sqlite3` | Embedded SQLite (`-json`) | `_mukti_input(raw)`, `_mukti_args(raw)`, auto JSON `SELECT` output |
| `@lua` | `@luajit` | LuaJIT / Lua 5.x | `mukti.input()`, `emit()`, `args()`, `env()`, `log()`, `exit()`, `call()` |
| `@php` | — | PHP CLI (Composer aware) | `Mukti::input()`, `emit()`, `args()`, `env()`, `log()`, `exit()`, `call()` |
| `@c` | — | Compiled C11 (`-O2`, cached) | `#include "mukti.h"` (`mukti_input_raw()`, `mukti_emit_raw()`, ...) |
| `@cpp` | `@c++`, `@cxx` | Compiled C++20 (`-O2`, cached) | `#include "mukti.hpp"` (`mukti::input_raw()`, `mukti::emit_raw()`, ...) |
| `@rust` | `@rs` | `rustc` or Cargo (`// cargo-deps:`) | `mukti::input_raw()`, `emit_raw()`, `args_raw()`, `env()`, `log()`, `call_raw()` |
| `@go` | `@golang` | Compiled Go (`go.mod` aware) | `import "mukti_block/mukti"` (`Input()`, `Emit()`, `Args()`, `Call()`, ...) |
| `@nim` | — | Compiled Nim (`nim c`) | Env vars `MUKTI_INPUT_FILE` / `MUKTI_OUTPUT_FILE` |

---

## 7. Full CLI Command Reference

| Command | Description |
|---------|-------------|
| `mksh init [dir] [--force]` | Create a new project (`mukti.json` + `src/main.mkti`) |
| `mksh run [script] [--parallel] [-j N] [--env-file .env] [--json] [-- args...]` | Run a `.mkti` script (or `mukti.json` entry) |
| `mksh check [script]` | Validate `.mkti` syntax and check required runtimes on `PATH` |
| `mksh build [script]` | Pre-compile C, C++, Rust, Go, and Nim blocks into `.mukti/cache` |
| `mksh bundle [--precompile] [script] [-o app]` | Package script into a standalone native executable |
| `mksh watch [script]` | Watch workspace files and re-run automatically on save |
| `mksh dockerfile [script] [-o Dockerfile]` | Generate a minimal production `Dockerfile` for the script's languages |
| `mksh script <name>` | Run a named script alias (`start`, `build`, `test`) from `mukti.json` |
| `mksh clean` | Remove `.mukti/` build cache artifacts |
| `mksh add <source>` | Install package from local path, `.zip`, `github:owner/repo`, or Git URL |
| `mksh install` / `update` / `remove <pkg>` | Manage dependencies in `mukti.json` & `mukti.lock` |
| `mksh list [--global]` / `search [q]` / `info <pkg>` | Browse and inspect installed MukutistSh packages |
| `mksh plugin list` / `plugin run <pkg> [-- args...]` | Execute installed packages as CLI plugins |
| `mksh compress <path> [-o out.zip]` | Native Deflate `.zip` file/directory compression |
| `mksh extract <file.zip> [-o dir]` | Safe `.zip` extraction (protected against Zip Slip) |
| `mksh image compress <in> [-q 80] [-o out]` | Native PNG/JPEG/WebP/BMP/GIF optimization & conversion |
| `mksh image resize <in> [--width W] [--height H] [-o out]` | Aspect-preserving or exact image resizing |
| `mksh image info <in>` | Inspect image dimensions, color format, and byte size |
| `mksh file analyze <path>` | Detect file magic bytes, line count, SHA-256, and `.zip` entry stats |
| `mksh hash <file> [--algo sha256\|sha512]` | Streaming cryptographic file checksum |
| `mksh json format <file> [-c] [-i]` / `json validate <file>` | Pretty-print, minify, or validate JSON |
| `mksh system info` / `system process [-l 15] [-f name]` | Host OS, CPU, RAM, runtime status, and top active processes |
| `mksh -v` / `--version` / `help` | Version and CLI help |

---

## 8. Complete Example Applications

- **[examples/telegram-bot](examples/telegram-bot) (`OmniTeleBot`)** — Full **10-language Telegram Bot + Local Web Chat Simulator** using `grammy`, `qrcode`, `Pillow`, `psutil`, `serde`/`sha2`, `github.com/google/uuid`, C11 fractals, C++20 math, SQLite XP/notes DB, and LuaJIT RPG/gacha.
- **[examples/omni-app](examples/omni-app) (`OmniVault`)** — Unified **10-language** system telemetry auditor, SQLite history vault, and installable PWA.
- **[examples/polyglot-web](examples/polyglot-web) (`Polyglot Web Lab`)** — Interactive multi-language web dashboard with live per-language endpoints.

## Detailed Docs

- [Design Blueprint](design.md) • [Architecture](docs/architecture.md) • [Syntax Reference](docs/syntax.md) • [Runtime & IPC](docs/runtime.md) • [Package System](docs/package-system.md) • [Roadmap](docs/roadmap.md)

## License

[MIT](LICENSE)
