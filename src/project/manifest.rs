use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LanguageRequirement {
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestSettings {
    #[serde(default)]
    pub parallel: bool,
    #[serde(default = "default_true")]
    pub cache: bool,
    #[serde(default = "default_true")]
    pub stop_on_error: bool,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

fn default_true() -> bool {
    true
}

impl Default for ManifestSettings {
    fn default() -> Self {
        Self {
            parallel: false,
            cache: true,
            stop_on_error: true,
            timeout_secs: Some(60),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MuktiManifest {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub languages: BTreeMap<String, LanguageRequirement>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub scripts: BTreeMap<String, String>,
    #[serde(default)]
    pub settings: ManifestSettings,
}

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_engine() -> String {
    "mukutistsh".to_string()
}

fn default_entry() -> String {
    "src/main.mkti".to_string()
}

impl MuktiManifest {
    pub fn default_for(name: &str) -> Self {
        let mut languages = BTreeMap::new();
        languages.insert("python".into(), LanguageRequirement { required: true });
        languages.insert("node".into(), LanguageRequirement { required: false });
        languages.insert("rust".into(), LanguageRequirement { required: false });
        languages.insert("c".into(), LanguageRequirement { required: false });
        languages.insert("go".into(), LanguageRequirement { required: false });
        languages.insert("nim".into(), LanguageRequirement { required: false });

        let mut scripts = BTreeMap::new();
        scripts.insert("start".into(), "run src/main.mkti".into());
        scripts.insert("build".into(), "build src/main.mkti".into());
        scripts.insert("test".into(), "check src/main.mkti".into());
        scripts.insert("check".into(), "check src/main.mkti".into());

        Self {
            name: name.to_string(),
            version: default_version(),
            description: "Multi-language MukutistSh project".to_string(),
            engine: default_engine(),
            entry: default_entry(),
            languages,
            dependencies: BTreeMap::new(),
            scripts,
            settings: ManifestSettings::default(),
        }
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            MuktiError::io(format!("Failed to read manifest '{}'", path.display()), e)
        })?;
        serde_json::from_str(&raw).map_err(|e| MuktiError::Manifest {
            message: format!("Invalid manifest '{}': {e}", path.display()),
        })
    }

    pub fn to_file(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, format!("{json}\n")).map_err(|e| {
            MuktiError::io(format!("Failed to write manifest '{}'", path.display()), e)
        })
    }
}

/// Walk `start_dir` and its ancestors to find `mukti.json`.
pub fn find_manifest(start_dir: &Path) -> Option<PathBuf> {
    let mut current = Some(start_dir);
    while let Some(dir) = current {
        let candidate = dir.join("mukti.json");
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}
