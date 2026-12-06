use std::path::PathBuf;

use crate::error::{MuktiError, Result};
use crate::languages::c::ensure_c_headers;
use crate::languages::{compile_step, exe_filename, extract_comment_flags, PreparedEnv};

const MUKTI_CPP_HEADER: &str = r#"#ifndef MUKTI_HPP
#define MUKTI_HPP

#include <cstdlib>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include "mukti.h"

namespace mukti {

inline std::string input_raw() {
    char *raw = mukti_input_raw();
    if (!raw) return "null";
    std::string out(raw);
    mukti_free(raw);
    return out;
}

inline void emit_raw(const std::string &json_str) {
    mukti_emit_raw(json_str.c_str());
}

inline std::string args_raw() {
    return std::string(mukti_args_raw());
}

inline std::string env(const std::string &key, const std::string &fallback = "") {
    const char *v = std::getenv(key.c_str());
    return v ? std::string(v) : fallback;
}

inline void log(const std::string &msg) {
    std::cout << "[Mukti] " << msg << "\n";
}

[[noreturn]] inline void exit(int code = 0) {
    std::exit(code);
}

} // namespace mukti

#endif
"#;

pub fn compile(ctx: &PreparedEnv<'_>) -> Result<PathBuf> {
    let include_dir = ensure_c_headers(ctx.work_dir)?;
    let hpp_path = include_dir.join("mukti.hpp");
    if !hpp_path.exists() {
        std::fs::write(&hpp_path, MUKTI_CPP_HEADER)
            .map_err(|e| MuktiError::io("Failed to write mukti.hpp", e))?;
    }

    let src_path = ctx.work_dir.join(format!("block_{}.cpp", ctx.block.index));
    let bin_path = ctx
        .work_dir
        .join(exe_filename(&format!("block_{}_cpp", ctx.block.index)));
    std::fs::write(&src_path, &ctx.block.code)
        .map_err(|e| MuktiError::io("Failed to write C++ block", e))?;

    let mut compile_args = vec![
        "-std=c++20".to_string(),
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
