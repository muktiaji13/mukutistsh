use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::package::manifest::PackageManifest;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegistryEntry {
    pub name: String,
    pub version: String,
    pub description: String,
    pub installed: bool,
}

pub fn search_store_and_registry(store_dir: &Path, query: &str) -> Vec<RegistryEntry> {
    let needle = query.trim().to_ascii_lowercase();
    let mut entries = Vec::new();

    if store_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(store_dir) {
            for item in rd.flatten() {
                let pkg_json = item.path().join("package.json");
                if let Ok(pkg) = PackageManifest::from_file(&pkg_json) {
                    if needle.is_empty()
                        || pkg.name.to_ascii_lowercase().contains(&needle)
                        || pkg.description.to_ascii_lowercase().contains(&needle)
                    {
                        entries.push(RegistryEntry {
                            name: pkg.name,
                            version: pkg.version,
                            description: pkg.description,
                            installed: true,
                        });
                    }
                }
            }
        }
    }

    if let Some(parent) = store_dir.parent() {
        let index_file = parent.join("registry.json");
        if let Ok(raw) = std::fs::read_to_string(index_file) {
            if let Ok(remote_list) = serde_json::from_str::<Vec<RegistryEntry>>(&raw) {
                for entry in remote_list {
                    if entries.iter().any(|e| e.name == entry.name) {
                        continue;
                    }
                    if needle.is_empty()
                        || entry.name.to_ascii_lowercase().contains(&needle)
                        || entry.description.to_ascii_lowercase().contains(&needle)
                    {
                        entries.push(entry);
                    }
                }
            }
        }
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}
