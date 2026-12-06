use std::path::{Path, PathBuf};

use crate::error::{MuktiError, Result};
use crate::project::manifest::MuktiManifest;

const STARTER_SCRIPT: &str = r#"# MukutistSh starter multi-language script

@python
args = mukti.args()
payload = {"project": "mukutistsh", "numbers": [10, 20, 30, 40], "args": args}
total = sum(payload["numbers"])
print(f"Processing data with Python, total={total}")
mukti.emit({"status": "success", "total": total, "args": args})
@end

@node
const prev = mukti.input();
console.log("Node received from Python:", JSON.stringify(prev));
mukti.emit({ status: "done", doubled: prev.total * 2 });
@end
"#;

pub fn init_project(dir: &Path, name: Option<&str>, force: bool) -> Result<PathBuf> {
    let manifest_path = dir.join("mukti.json");
    if manifest_path.exists() && !force {
        return Err(MuktiError::ProjectExists {
            path: manifest_path.display().to_string(),
        });
    }

    let resolved_name = name
        .map(|s| s.to_string())
        .or_else(|| {
            dir.file_name()
                .and_then(|n| n.to_str())
                .filter(|s| !s.is_empty() && *s != ".")
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "mukutist-app".to_string());

    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir).map_err(|e| {
        MuktiError::io(
            format!("Failed to create project directory '{}'", src_dir.display()),
            e,
        )
    })?;

    let manifest = MuktiManifest::default_for(&resolved_name);
    manifest.to_file(&manifest_path)?;

    let main_script = src_dir.join("main.mkti");
    if !main_script.exists() || force {
        std::fs::write(&main_script, STARTER_SCRIPT).map_err(|e| {
            MuktiError::io(
                format!("Failed to write starter script '{}'", main_script.display()),
                e,
            )
        })?;
    }

    Ok(manifest_path)
}

pub fn clean_project(dir: &Path) -> Result<usize> {
    let cache_dir = dir.join(".mukti");
    if !cache_dir.exists() {
        return Ok(0);
    }

    let entries = count_entries(&cache_dir);
    std::fs::remove_dir_all(&cache_dir).map_err(|e| {
        MuktiError::io(
            format!("Failed to clean cache directory '{}'", cache_dir.display()),
            e,
        )
    })?;
    Ok(entries.max(1))
}

fn count_entries(dir: &Path) -> usize {
    let mut count = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            count += 1;
            let p = entry.path();
            if p.is_dir() {
                count += count_entries(&p);
            }
        }
    }
    count
}
