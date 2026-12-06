# OmniTeleBot (`examples/telegram-bot`)

A full-featured **10-language Telegram Bot + Local Web Chat Simulator** built on **MukutistSh (`mksh`)**, using real external dependencies across ecosystems:

| Language | External Dependencies | Bot Commands Handled |
|----------|-----------------------|----------------------|
| **TypeScript (`@ts`)** | `npm`: `grammy`, `qrcode` | Main Telegram polling engine, inline keyboards, `/start`, `/help`, `/qr <url>` |
| **Python (`@python`)** | `.venv` (`pip`): `pillow`, `psutil` | `/card [subtitle]` — draws a custom `760x380` PNG profile/system status card |
| **C11 (`@c`)** | `-lm` + `mksh image compress` | `/fractal [seahorse\|julia\|elephant\|overview]` — renders `640x400` fractal PNG |
| **C++20 (`@cpp`)** | C++20 STL `<cmath>` / `<chrono>` | `/factor <n>` — prime factorization, divisor count $\tau(n)$, and Euler totient $\phi(n)$ |
| **Rust (`@rust`)** | `Cargo`: `serde`, `serde_json`, `sha2` | `/vault <text>` (SHA-256 & bit-entropy inspector) & `/passwd [len]` (CSPRNG secret generator) |
| **Go (`@go`)** | `go.mod`: `github.com/google/uuid` | `/uuid` (UUIDv4 + UUIDv7) & `/netcheck [urls...]` (concurrent goroutine HTTP prober) |
| **SQLite (`@sql`)** | Zero-daemon `.mukti/telebot.db` | Automatic XP/Level tracking, `/me`, `/top`, `/note add\|list\|del` |
| **LuaJIT (`@lua`)** | Built-in Mukti JSON codec | `/quest` & `/gacha` — mini-RPG combat & weighted rarity gacha with XP/Gold rewards |
| **Node.js (`@node`)** | Vector SVG synthesizer | `/chart` — dynamic SVG bar chart of popular bot commands |
| **Bash (`@sh`)** | `mksh compress` & `mksh hash` | `/sys` (OS telemetry) & `/backup` (zips SQLite DB + SHA-256 checksum document) |

## Quick Start

### Mode 1: Instant Local Telegram Chat Simulator (No Token Required!)

```bash
cd examples/telegram-bot
../../target/release/mksh run
```

Open **`http://127.0.0.1:8095`** in your browser to chat with OmniTeleBot interactively, click all 10-language command buttons, and view rendered PNG cards, fractals, QR codes, and `.zip` backups!

### Mode 2: Connect Live to Real Telegram (`@BotFather`)

1. Chat with `@BotFather` on Telegram -> `/newbot` -> copy your token.
2. Edit [`.env`](.env) and paste:
   ```env
   TELEGRAM_BOT_TOKEN="123456789:ABCdef..."
   ```
3. Run `../../target/release/mksh run` (or bundle into a standalone native binary `../../target/release/mksh bundle -o ./omnitelebot && ./omnitelebot`)!
