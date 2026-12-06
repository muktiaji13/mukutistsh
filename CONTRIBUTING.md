# Contributing to MukutistSh

Thank you for contributing to **MukutistSh** (`mukutistsh` / `mksh`)!

## Development Workflow

1. Install the Rust toolchain (`rustc` & `cargo`).
2. Install runtimes used by integration tests (`python3`, `node`, `gcc`/`clang`, `go`; `nim` optional).
3. Run formatting, lints, and the full test suite before submitting changes:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Architecture Principles

- **Zero background daemon**: Keep idle memory footprint zero; resolve compilers and interpreters lazily.
- **Cross-platform portability**: Avoid Unix-only shell assumptions in core paths so Linux, Android (Termux), Windows, and macOS work consistently.
- **Minimal dependencies**: Only add crates when they provide clear value without bloating binary size or compile time.
