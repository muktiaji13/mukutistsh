# Polyglot Web Lab (`examples/polyglot-web`)

A full-stack multi-language showcase website built on **MukutistSh** (`mksh`), where **each language contributes its own specialized feature**:

| Language | Role in Polyglot Web Lab | Script |
|----------|--------------------------|--------|
| **Python** (`@python`) | Statistical engine (mean, median, std-dev), token frequency counter, and character Shannon entropy | [python_stats.mkti](src/tasks/python_stats.mkti) & [lab-seed](packages/lab-seed/src/main.mkti) |
| **C11** (`@c`) | Native `-O2` Mandelbrot fractal escape-time renderer + 64-bit FNV-1a & IEEE 802.3 CRC32 bitwise checksums | [c_fractal.mkti](src/tasks/c_fractal.mkti) |
| **Rust** (`@rust`) | Memory-safe Sieve of Eratosthenes, twin-prime counter, and Collatz hailstone longest-chain finder | [rust_sieve.mkti](src/tasks/rust_sieve.mkti) |
| **Node.js** (`@node`) | Safe Markdown-to-HTML compiler and dynamic vector `<svg>` bar chart synthesizer | [node_render.mkti](src/tasks/node_render.mkti) |
| **Go** (`@go`) | Concurrent HTTP web server, `mksh` task orchestrator, and lock-free multi-goroutine Monte Carlo $\pi$ engine | [main.mkti](src/main.mkti) |

## Run It

```bash
cd examples/polyglot-web

# Optional: run the 5-language sequential IPC chain in CLI mode
../../target/release/mksh script pipeline

# Launch the interactive web studio on http://127.0.0.1:8080
../../target/release/mksh run
```

To bind a custom port:

```bash
../../target/release/mksh run -- 3000
```
