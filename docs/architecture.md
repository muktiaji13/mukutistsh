# MukutistSh Architecture

## Overview

MukutistSh (`mukutistsh` / `mksh`) is a single-binary native Rust CLI toolkit with zero background daemons and lazy runtime resolution.

```text
CLI Core (clap) ──► Project & Package Manager (mukti.json / mukti.lock)
                ├──► Script Parser & Validator (.mkti + @import)
                ├──► Execution Engine (Sequential IPC / Parallel Scheduler / Build Cache)
                └──► Native Utility Engine (ZIP, Image, SHA-256/512, JSON, System/Process, File Analyze)
```

## Core Modules

- `src/cli/` — Argument parsing (`-v`/`-V`/`--version`) and command dispatch.
- `src/script/` — Line-accurate `.mkti` block parser (`@<lang>` ... `@end`), `@import <pkg>` expansion with cycle detection, and validator.
- `src/runtime/` — `PATH` runtime discovery (`resolver.rs`), content-addressed SHA-256 binary build cache (`cache.rs`), bounded subprocess execution with timeout and output caps (`process.rs`), sequential JSON IPC (`ipc.rs`), and bounded worker-pool parallel scheduler (`scheduler.rs`).
- `src/languages/` — Adapters and built-in `mukti` SDK shims for Python, Node.js, C, Rust, Go, and Nim.
- `src/package/` — Local, `.zip`, and Git (`git+` / `github:`) package installer, `mukti.lock` integrity tracking, registry search, and CLI plugin execution.
- `src/utilities/` — Pure-Rust native utilities (`compression.rs`, `image.rs`, `file_analyze.rs`, `hashing.rs`, `json.rs`, `system.rs`).
