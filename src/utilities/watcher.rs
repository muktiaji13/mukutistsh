use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::error::{MuktiError, Result};

/// Snapshot `(relative_path, size, modified_nanos)` across project source files for change detection.
pub fn snapshot_workspace_mtime(root: &Path) -> Result<BTreeMap<PathBuf, (u64, u128)>> {
    let mut map = BTreeMap::new();
    collect_mtimes(root, root, &mut map)?;
    Ok(map)
}

fn collect_mtimes(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<PathBuf, (u64, u128)>,
) -> Result<()> {
    if current.is_file() {
        record_file(root, current, out);
        return Ok(());
    }
    if !current.is_dir() {
        return Ok(());
    }

    for entry in std::fs::read_dir(current)
        .map_err(|e| MuktiError::io("Failed scanning directory for watch mode", e))?
        .flatten()
    {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(
            name_str.as_ref(),
            ".git" | "target" | ".mukti" | "node_modules" | ".venv" | "venv" | "dist"
        ) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_mtimes(root, &path, out)?;
        } else if path.is_file() {
            record_file(root, &path, out);
        }
    }
    Ok(())
}

fn record_file(root: &Path, file: &Path, out: &mut BTreeMap<PathBuf, (u64, u128)>) {
    if let Ok(meta) = std::fs::metadata(file) {
        let nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let rel = file.strip_prefix(root).unwrap_or(file).to_path_buf();
        out.insert(rel, (meta.len(), nanos));
    }
}
