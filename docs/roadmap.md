# Development Roadmap Status

- [x] **Stage 0 — Project Foundation**: Rust workspace, dual binaries (`mukutistsh`, `mksh`), structured error codes, `-v`/`-V`/`--version`.
- [x] **Stage 1 — CLI Core**: `init`, `run`, `build`, `check`, `script`, `clean`, `mukti.json`.
- [x] **Stage 2 — Script Parser**: `.mkti` `@<lang>` ... `@end` blocks, `@import` package inclusion, syntax validator.
- [x] **Stage 3 — Runtime Integration**: Python & Node.js interpreters, live output streaming, timeout & output caps.
- [x] **Stage 4 — Compiled Language Support**: C, Rust, Go, Nim adapters + content-addressed `.mukti/cache` binary caching.
- [x] **Stage 5 — IPC & Scheduler**: Sequential JSON IPC + `mukti` SDK helpers + bounded `--parallel` worker pool with Result Aggregator.
- [x] **Stage 6 — Utility Engine**: `compress`, `extract`, `image` (`compress`, `resize`, `info`), `file analyze`, `hash` (`sha256`, `sha512`), `json` (`format`, `validate`), `system` (`info`, `process`).
- [x] **Stage 7 — Package Manager & Plugins**: Local, `.zip`, and Git sources, `mukti.lock`, `add`/`remove`/`install`/`update`/`list`/`search`/`info`, `plugin`.
- [ ] **Stage 8 — Extended Cross-Platform CI Matrix**: Automated Termux ARM64 & Windows runner release pipelines.
- [ ] **Stage 9 — Hosted Central Registry**: Public web registry service for `mksh search` / `mksh publish`.
