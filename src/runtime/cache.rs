use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tempfile::{NamedTempFile, TempDir};

use crate::error::{MuktiError, Result};
use crate::languages::{build_or_get_compiled_binary, exe_filename, PreparedEnv};
use crate::runtime::ipc::IpcContext;
use crate::runtime::process::DEFAULT_MAX_OUTPUT_BYTES;
use crate::runtime::resolver::{resolve_all_required, RuntimeSpec};
use crate::script::block::{Language, ScriptBlock};
use crate::script::validator::validate_script;

const CACHE_SCHEMA: &str = "mukutistsh-cache-v2";

#[derive(Debug, Clone)]
pub struct BuildSummary {
    pub total_blocks: usize,
    pub compiled_blocks: usize,
    pub cache_hits: usize,
    pub artifacts: Vec<PathBuf>,
}

pub fn compute_cache_key(language: Language, compiler: &Path, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(CACHE_SCHEMA.as_bytes());
    hasher.update(b"\0");
    hasher.update(language.canonical_name().as_bytes());
    hasher.update(b"\0");
    hasher.update(compiler.to_string_lossy().as_bytes());
    hasher.update(b"\0");
    hasher.update(code.as_bytes());
    let digest = hasher.finalize();

    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn lookup_cached_binary(cache_dir: &Path, key: &str, language: Language) -> Option<PathBuf> {
    let filename = exe_filename(&format!("{key}_{}", language.canonical_name()));
    let path = cache_dir.join(filename);
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

pub fn store_cached_binary(
    cache_dir: &Path,
    key: &str,
    language: Language,
    built_binary: &Path,
) -> Result<PathBuf> {
    std::fs::create_dir_all(cache_dir)
        .map_err(|e| MuktiError::io("Failed to create build cache directory", e))?;

    let filename = exe_filename(&format!("{key}_{}", language.canonical_name()));
    let dest = cache_dir.join(filename);

    let bytes = std::fs::read(built_binary)
        .map_err(|e| MuktiError::io("Failed reading compiled binary for cache", e))?;

    let mut tmp = NamedTempFile::new_in(cache_dir)
        .map_err(|e| MuktiError::io("Failed creating temp file in cache dir", e))?;
    tmp.write_all(&bytes)
        .map_err(|e| MuktiError::io("Failed writing cached binary", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(tmp.path(), perms)
            .map_err(|e| MuktiError::io("Failed setting executable permissions on cache", e))?;
    }

    tmp.persist(&dest)
        .map_err(|e| MuktiError::io("Failed persisting cached binary", e.error))?;

    Ok(dest)
}

/// Pre-compile all compiled language blocks (`C`, `Rust`, `Go`, `Nim`) into `cache_dir`.
pub fn build_script(
    script_path: &Path,
    blocks: &[ScriptBlock],
    cache_dir: &Path,
    timeout_secs: Option<u64>,
) -> Result<BuildSummary> {
    let report = validate_script(blocks)?;
    let compiled_langs: Vec<Language> = report
        .languages
        .into_iter()
        .filter(|l| l.is_compiled())
        .collect();

    std::fs::create_dir_all(cache_dir)
        .map_err(|e| MuktiError::io("Failed to create cache directory", e))?;

    if compiled_langs.is_empty() {
        return Ok(BuildSummary {
            total_blocks: blocks.len(),
            compiled_blocks: 0,
            cache_hits: 0,
            artifacts: Vec::new(),
        });
    }

    let resolved = resolve_all_required(&compiled_langs)?;
    let runtime_map: HashMap<Language, RuntimeSpec> =
        resolved.into_iter().map(|s| (s.language, s)).collect();

    let ipc = IpcContext::new(Vec::new())?;
    let _temp_guard = TempDir::new().map_err(|e| MuktiError::io("Temp build dir error", e))?;
    let timeout = timeout_secs.map(Duration::from_secs);

    let mut compiled_blocks = 0usize;
    let mut cache_hits = 0usize;
    let mut artifacts = Vec::new();

    for block in blocks.iter().filter(|b| b.language.is_compiled()) {
        let runtime = runtime_map
            .get(&block.language)
            .expect("compiled language resolved");
        let ipc_paths = ipc.prepare_block_files(block.index)?;
        let ctx = PreparedEnv {
            script_path,
            block,
            runtime,
            work_dir: ipc.work_dir(),
            cache_dir: Some(cache_dir),
            ipc_paths: &ipc_paths,
            args_json: ipc.args_json(),
            timeout,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            working_dir: None,
            extra_env: &[],
            stream_live: false,
        };

        let (artifact, was_hit) = build_or_get_compiled_binary(&ctx)?;
        if was_hit {
            cache_hits += 1;
        } else {
            compiled_blocks += 1;
        }
        artifacts.push(artifact);
    }

    Ok(BuildSummary {
        total_blocks: blocks.len(),
        compiled_blocks,
        cache_hits,
        artifacts,
    })
}
