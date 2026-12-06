# OmniVault (`examples/omni-app`)

A unified **10-language application** orchestrated by MukutistSh (`mksh`) in a single [src/main.mkti](src/main.mkti) pipeline:

1. **Shell (`@sh`)** — OS kernel, architecture, and UTC timestamp collection
2. **Python (`@python`)** — Load-average & telemetry Shannon entropy + `.env` configuration
3. **C11 (`@c`)** — 64-bit `FNV-1a` hardware-style integrity seal
4. **C++20 (`@cpp`)** — Euclidean health vector index (`<cmath>`)
5. **Rust (`@rust`)** — Memory-safe prime sieve integrity benchmark
6. **SQLite (`@sql`)** — Persistent zero-daemon audit history database (`.mukti/omnivault.db`)
7. **LuaJIT (`@lua`)** — Policy & alert threshold evaluation over historical rows
8. **TypeScript (`@ts`)** — Strongly-typed schema validation
9. **Node.js (`@node`)** — Installable Desktop/Mobile PWA generator (`dist/index.html` + `manifest.webmanifest`)
10. **Go (`@go`)** — Executive CLI report & optional PWA HTTP server (`--serve`)

## Usage

```bash
cd examples/omni-app

# Run the 10-language audit pipeline
../../target/release/mksh run

# Serve the generated PWA on http://127.0.0.1:8090
../../target/release/mksh run -- --serve

# Bundle into a standalone native Linux/Windows executable!
../../target/release/mksh bundle -o ./omnivault
./omnivault

# Generate a tailored minimal Dockerfile for cloud hosting
../../target/release/mksh dockerfile
```
