use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackageManifest {
    pub name: String,
    #[serde(default = "default_pkg_version")]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_license")]
    pub license: String,
    #[serde(default = "default_main")]
    pub main: String,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub runtime: BTreeMap<String, bool>,
}

fn default_pkg_version() -> String {
    "0.1.0".to_string()
}

fn default_license() -> String {
    "MIT".to_string()
}

fn default_main() -> String {
    "src/main.mkti".to_string()
}

impl PackageManifest {
    pub fn from_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            MuktiError::io(
                format!("Failed to read package manifest '{}'", path.display()),
                e,
            )
        })?;
        serde_json::from_str(&raw).map_err(|e| MuktiError::Package {
            message: format!("Invalid package.json at '{}': {e}", path.display()),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockedPackage {
    pub version: String,
    pub source: String,
    pub resolved_path: String,
    pub integrity_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MuktiLockfile {
    pub lockfile_version: u32,
    pub packages: BTreeMap<String, LockedPackage>,
}

impl Default for MuktiLockfile {
    fn default() -> Self {
        Self {
            lockfile_version: 1,
            packages: BTreeMap::new(),
        }
    }
}

impl MuktiLockfile {
    pub fn from_file(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|e| MuktiError::io("Failed to read mukti.lock", e))?;
        serde_json::from_str(&raw).map_err(|e| MuktiError::Package {
            message: format!("Corrupt mukti.lock: {e}"),
        })
    }

    pub fn to_file(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, format!("{json}\n"))
            .map_err(|e| MuktiError::io("Failed to write mukti.lock", e))
    }
}
