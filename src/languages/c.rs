use std::path::{Path, PathBuf};

use crate::error::{MuktiError, Result};
use crate::languages::{compile_step, exe_filename, extract_comment_flags, PreparedEnv};

pub const MUKTI_C_HEADER: &str = r#"#ifndef MUKTI_H
#define MUKTI_H

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static inline char* mukti_input_raw(void) {
    const char *path = getenv("MUKTI_INPUT_FILE");
    if (!path || !*path) {
        char *fallback = (char *)malloc(5);
        if (fallback) memcpy(fallback, "null", 5);
        return fallback;
    }
    FILE *fp = fopen(path, "rb");
    if (!fp) {
        char *fallback = (char *)malloc(5);
        if (fallback) memcpy(fallback, "null", 5);
        return fallback;
    }
    if (fseek(fp, 0, SEEK_END) != 0) {
        fclose(fp);
        return NULL;
    }
    long len = ftell(fp);
    if (len < 0) {
        fclose(fp);
        return NULL;
    }
    rewind(fp);
    char *buf = (char *)malloc((size_t)len + 1);
    if (!buf) {
        fclose(fp);
        return NULL;
    }
    size_t read_bytes = fread(buf, 1, (size_t)len, fp);
    buf[read_bytes] = '\0';
    fclose(fp);
    return buf;
}

static inline int mukti_emit_raw(const char *json_str) {
    const char *path = getenv("MUKTI_OUTPUT_FILE");
    if (!path || !*path || !json_str) return -1;
    FILE *fp = fopen(path, "wb");
    if (!fp) return -1;
    size_t len = strlen(json_str);
    size_t written = fwrite(json_str, 1, len, fp);
    fclose(fp);
    return written == len ? 0 : -1;
}

static inline const char* mukti_args_raw(void) {
    const char *raw = getenv("MUKTI_ARGS_JSON");
    return raw ? raw : "[]";
}

static inline const char* mukti_env(const char *key) {
    return key ? getenv(key) : NULL;
}

static inline void mukti_log(const char *msg) {
    printf("[Mukti] %s\n", msg ? msg : "");
}

static inline void mukti_exit(int code) {
    exit(code);
}

static inline void mukti_free(void *ptr) {
    free(ptr);
}

#endif
"#;

pub fn ensure_c_headers(work_dir: &Path) -> Result<PathBuf> {
    let include_dir = work_dir.join("include");
    let header_path = include_dir.join("mukti.h");
    if !header_path.exists() {
        std::fs::create_dir_all(&include_dir)
            .map_err(|e| MuktiError::io("Failed to create C include dir", e))?;
        std::fs::write(&header_path, MUKTI_C_HEADER)
            .map_err(|e| MuktiError::io("Failed to write mukti.h", e))?;
    }
    Ok(include_dir)
}

pub fn compile(ctx: &PreparedEnv<'_>) -> Result<PathBuf> {
    let include_dir = ensure_c_headers(ctx.work_dir)?;

    let src_path = ctx.work_dir.join(format!("block_{}.c", ctx.block.index));
    let bin_path = ctx
        .work_dir
        .join(exe_filename(&format!("block_{}_c", ctx.block.index)));
    std::fs::write(&src_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write C block", e))?;

    let mut compile_args = vec![
        "-std=c11".to_string(),
        "-O2".to_string(),
        "-I".to_string(),
        include_dir.to_string_lossy().into_owned(),
        src_path.to_string_lossy().into_owned(),
        "-o".to_string(),
        bin_path.to_string_lossy().into_owned(),
    ];
    compile_args.extend(extract_comment_flags(&ctx.block.code));
    #[cfg(unix)]
    if !compile_args.iter().any(|f| f == "-lm") {
        compile_args.push("-lm".to_string());
    }

    compile_step(&ctx.runtime.executable, &compile_args, None, ctx)?;
    Ok(bin_path)
}
