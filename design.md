# MukutistSh — Project Blueprint & MVP 0.1 Design

**MULTI-LANGUAGE SCRIPTING & UNIVERSAL CLI TOOLKIT**

- **Nama proyek:** MukutistSh
- **Nama executable utama:** `mukutistsh`
- **Alias CLI:** `mksh`
- **Ekstensi script:** `.mkti`
- **Manifest project:** `mukti.json`
- **Bahasa core:** Rust
- **Target platform:** Linux, Android (Termux), Windows, macOS, BSD

---

## 1. Visi dan Tujuan

MukutistSh adalah native command-line toolkit berbasis Rust yang menggabungkan multi-language script orchestration, built-in utilities, automation, dan fondasi package management dalam satu ekosistem.

Tujuan utama:
1. Menjalankan beberapa bahasa pemrograman dalam satu file `.mkti` melalui satu CLI.
2. Mengatur urutan eksekusi dan pertukaran data antarbahasa secara aman dan terstruktur.
3. Menyediakan utilitas CLI native (kompresi file, hashing, JSON tools, system info) tanpa runtime eksternal.
4. Menjaga konsumsi resource tetap rendah (zero background daemon, lazy runtime loading).
5. Mendukung alur kerja lintas platform (Linux, Termux, Windows).

---

## 2. Keputusan Desain MVP 0.1

### 2.1 Sintaks Blok `.mkti` (Final untuk MVP 0.1)

Untuk menghindari konflik kurung kurawal `{ }` pada literal string, dict/f-string Python, raw string Rust, regex JS, maupun blok fungsi C/Go, file `.mkti` menggunakan **delimiter eksplisit `@lang` ... `@end`**:

```text
# Komentar di luar blok menggunakan '#' atau '//'
@python
print("Processing data with Python")
mukti.emit({"status": "success", "value": 100})
@end

@node
const prev = mukti.input();
console.log("Node received:", prev.value);
mukti.emit({ doubled: prev.value * 2 });
@end

@c
#include <stdio.h>
#include "mukti.h"

int main(void) {
    printf("C block executed\n");
    return 0;
}
@end

@rust
fn main() {
    let input = mukti::input_raw();
    println!("Rust received raw JSON: {}", input);
}
@end
```

Aturan parser `.mkti`:
- Header blok dimulai di awal baris (setelah spasi opsional): `@<bahasa>` (misal `@python`, `@node`, `@rust`, `@c`, `@go`, `@nim`).
- Alias bahasa yang diterima dan dinormalisasi: `py` -> `python`, `js`/`javascript`/`nodejs` -> `node`, `rs` -> `rust`, `golang` -> `go`.
- Penutup blok adalah baris yang setelah di-trim bernilai tepat `@end`.
- Setiap blok menyimpan nomor baris awal (`start_line`) pada file `.mkti` agar pelaporan error parser/validator akurat.
- Teks non-kosong dan non-komentar di luar blok `@lang ... @end` ditolak dengan pesan error dan nomor baris.
- Blok yang belum ditutup dengan `@end` sampai akhir file ditolak sebagai error sintaks.

### 2.2 Mekanisme Eksekusi & Runtime Lazy Loading

- Eksekusi default berjalan **sekuensial** sesuai urutan blok di `.mkti`.
- Runtime/compiler hanya dicari dan dipanggil saat ada blok bahasa tersebut (on-demand / lazy).
- Bahasa yang didukung:
  - **Python** (`python3` / `python`) — interpreter
  - **Node.js** (`node`) — runtime JS
  - **C** (`gcc` / `clang` / `cc`) — compile ke binary sementara lalu eksekusi
  - **Rust** (`rustc`) — compile ke binary sementara lalu eksekusi
  - **Go** (`go`) — compile/run melalui direktori build sementara
  - **Nim** (`nim`) — adapter siap pakai saat `nim` tersedia di `PATH`
- Keamanan & batas proses:
  - Mendukung timeout per blok (`--timeout <detik>`).
  - Mendukung batas ukuran output (`--max-output <bytes>`) untuk mencegah memory spike.
  - Tidak ada daemon background dan tidak ada instalasi package otomatis saat script dijalankan.
  - Temporary directory dikelola otomatis dan dibersihkan setelah selesai (kecuali mode cache/debug).

### 2.3 Interoperability (JSON IPC)

Setiap eksekusi `.mkti` membuat direktori IPC sementara dan menyuntikkan environment variables standar ke setiap subprocess:
- `MUKTI_SCRIPT`: path script `.mkti`
- `MUKTI_BLOCK_INDEX`: indeks blok (`0`, `1`, ...)
- `MUKTI_BLOCK_LANG`: nama bahasa kanonik
- `MUKTI_INPUT_FILE`: path file JSON berisi output blok sebelumnya (atau `null` jika belum ada)
- `MUKTI_OUTPUT_FILE`: path tempat blok menulis payload JSON untuk blok berikutnya
- `MUKTI_ARGS_JSON`: JSON array argumen CLI yang diteruskan ke script

Selain mengakses environment variable langsung, MukutistSh menyediakan helper ringan otomatis per bahasa tanpa perlu install library pihak ketiga:
- **Python**: objek `mukti` tersedia otomatis (`mukti.input()`, `mukti.emit(val)`, `mukti.args()`, `mukti.env(k, default=None)`).
- **Node.js**: global `mukti` tersedia otomatis (`mukti.input()`, `mukti.emit(val)`, `mukti.args()`, `mukti.env(k, defaultVal)`).
- **C**: header `"mukti.h"` tersedia via `-I` (`mukti_input_raw()`, `mukti_emit_raw(json)`).
- **Rust**: crate `mukti` dikompilasi ringan sebagai rlib std-only dan ditautkan via `--extern mukti=...` (`mukti::input_raw()`, `mukti::emit_raw(json)`, `mukti::args_raw()`).

### 2.4 Manifest Project (`mukti.json`)

```json
{
  "name": "mukutist-demo",
  "version": "0.1.0",
  "description": "Multi-language MukutistSh project",
  "engine": "mukutistsh",
  "entry": "src/main.mkti",
  "languages": {
    "python": { "required": true },
    "rust": { "required": true },
    "node": { "required": false },
    "go": { "required": false },
    "c": { "required": false },
    "nim": { "required": false }
  },
  "dependencies": {},
  "scripts": {
    "start": "run src/main.mkti",
    "check": "check src/main.mkti"
  },
  "settings": {
    "parallel": false,
    "cache": true,
    "stop_on_error": true
  }
}
```

### 2.5 Command CLI Lengkap (Stages 0–7)

- `init [name] [--force]` — inisialisasi struktur project (`mukti.json`, `src/main.mkti`)
- `run [script] [--parallel] [-j <jobs>] [--no-cache] [--timeout <detik>] [--json] [-- <args>...]` — menjalankan `.mkti`
- `build [script] [--cache-dir <dir>]` — pra-kompilasi blok C/Rust/Go/Nim ke content-addressed cache `.mukti/cache`
- `check [script]` — validasi sintaks `.mkti`, direktif `@import`, dan ketersediaan runtime/compiler
- `script <name>` — menjalankan alias command (`start`, `build`, `test`, `check`, `clean`) dari `mukti.json`
- `clean` — membersihkan cache/artefak build lokal `.mukti`
- `add <source>` / `remove <name>` / `install` / `update [name]` / `list [--global]` / `search [query]` / `info <name>` — package manager lengkap dengan `mukti.lock` (local, `.zip`, `github:owner/repo`, Git URL)
- `plugin list` / `plugin run <name> [-- <args>...]` — menjalankan package terpasang sebagai ekstensi CLI
- `compress <input> [-o <output.zip>]` & `extract <archive.zip> [-o <dest>]` — kompresi & ekstraksi `.zip` dengan proteksi path traversal
- `image compress <in> [-q <1-100>]` / `image resize <in> [--width W] [--height H]` / `image info <in>` — pemrosesan gambar native
- `file analyze <path>` — analisis tipe file (magic bytes), ukuran, baris, SHA-256, dan statistik arsip `.zip`
- `hash <file> [--algo sha256|sha512]` — hitung checksum kriptografis streaming
- `json format <file> [-c] [-i]` / `json validate <file>` — validasi dan formatting JSON native
- `system info` / `system process [-l <N>] [-f <nama>]` — informasi OS, RAM, CPU, runtime, dan daftar proses aktif
- `version` / `-v` / `-V` / `--version` — informasi versi
- `help` / `--help` — bantuan CLI

---

## 3. Struktur Repository Target MVP 0.1

```text
MukutistSh/
├── Cargo.toml
├── design.md
├── README.md
├── .gitignore
├── docs/
│   └── plans/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── error.rs
│   ├── cli/
│   │   ├── mod.rs
│   │   ├── parser.rs
│   │   └── commands.rs
│   ├── project/
│   │   ├── mod.rs
│   │   ├── manifest.rs
│   │   └── init.rs
│   ├── script/
│   │   ├── mod.rs
│   │   ├── block.rs
│   │   ├── parser.rs
│   │   └── validator.rs
│   ├── runtime/
│   │   ├── mod.rs
│   │   ├── resolver.rs
│   │   ├── process.rs
│   │   ├── ipc.rs
│   │   └── executor.rs
│   ├── languages/
│   │   ├── mod.rs
│   │   ├── python.rs
│   │   ├── node.rs
│   │   ├── c.rs
│   │   ├── rust.rs
│   │   ├── go.rs
│   │   └── nim.rs
│   └── utilities/
│       ├── mod.rs
│       ├── compression.rs
│       ├── hashing.rs
│       ├── json.rs
│       └── system.rs
├── tests/
│   ├── cli_tests.rs
│   ├── parser_tests.rs
│   └── runtime_tests.rs
└── examples/
    ├── hello.mkti
    └── multi-language.mkti
```
