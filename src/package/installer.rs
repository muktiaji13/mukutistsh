use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use crate::error::{MuktiError, Result};
use crate::package::manifest::{LockedPackage, MuktiLockfile, PackageManifest};
use crate::package::registry::{search_store_and_registry, RegistryEntry};
use crate::package::resolver::{
    classify_source, default_package_store_dir, resolve_package_dir, PackageSource,
};
use crate::project::manifest::MuktiManifest;
use crate::runtime::process::{run_subprocess, ProcessConfig, StreamMode};
use crate::runtime::resolver::find_executable;
use crate::utilities::compression::extract_archive;
use crate::utilities::hashing::sha256_file;

pub struct PackageManager {
    store_dir: PathBuf,
}

impl Default for PackageManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PackageManager {
    pub fn new() -> Self {
        Self {
            store_dir: default_package_store_dir(),
        }
    }

    pub fn with_store_dir(store_dir: PathBuf) -> Self {
        Self { store_dir }
    }

    pub fn store_dir(&self) -> &Path {
        &self.store_dir
    }

    /// Add a package to `mukti.json`, install it into the store, and update `mukti.lock`.
    pub fn add(&self, project_dir: &Path, raw_source: &str) -> Result<PackageManifest> {
        let mut visited = HashSet::new();
        let (pkg, locked) = self.install_source_recursive(project_dir, raw_source, &mut visited)?;

        let manifest_path = project_dir.join("mukti.json");
        if manifest_path.is_file() {
            let mut manifest = MuktiManifest::from_file(&manifest_path)?;
            manifest
                .dependencies
                .insert(pkg.name.clone(), raw_source.to_string());
            manifest.to_file(&manifest_path)?;
        }

        let lock_path = project_dir.join("mukti.lock");
        let mut lock = MuktiLockfile::from_file(&lock_path)?;
        lock.packages.insert(pkg.name.clone(), locked);
        lock.to_file(&lock_path)?;

        Ok(pkg)
    }

    /// Remove a package from `mukti.json`, `mukti.lock`, and the store.
    pub fn remove(&self, project_dir: &Path, name: &str) -> Result<()> {
        let manifest_path = project_dir.join("mukti.json");
        if manifest_path.is_file() {
            let mut manifest = MuktiManifest::from_file(&manifest_path)?;
            manifest.dependencies.remove(name);
            manifest.to_file(&manifest_path)?;
        }

        let lock_path = project_dir.join("mukti.lock");
        if lock_path.is_file() {
            let mut lock = MuktiLockfile::from_file(&lock_path)?;
            lock.packages.remove(name);
            lock.to_file(&lock_path)?;
        }

        let pkg_dir = self.store_dir.join(name);
        if pkg_dir.exists() {
            std::fs::remove_dir_all(&pkg_dir).map_err(|e| {
                MuktiError::io(format!("Failed removing package '{}'", pkg_dir.display()), e)
            })?;
        }
        Ok(())
    }

    /// Install all dependencies declared in `mukti.json`.
    pub fn install_project(&self, project_dir: &Path) -> Result<usize> {
        let manifest_path = project_dir.join("mukti.json");
        let manifest = MuktiManifest::from_file(&manifest_path)?;
        let lock_path = project_dir.join("mukti.lock");
        let mut lock = MuktiLockfile::from_file(&lock_path)?;

        let mut count = 0usize;
        let mut visited = HashSet::new();
        for source in manifest.dependencies.values() {
            let (pkg, locked) =
                self.install_source_recursive(project_dir, source, &mut visited)?;
            lock.packages.insert(pkg.name, locked);
            count += 1;
        }

        lock.to_file(&lock_path)?;
        Ok(count)
    }

    /// Re-fetch one or all dependencies declared in `mukti.json`.
    pub fn update(&self, project_dir: &Path, target_name: Option<&str>) -> Result<usize> {
        let manifest_path = project_dir.join("mukti.json");
        let manifest = MuktiManifest::from_file(&manifest_path)?;
        let lock_path = project_dir.join("mukti.lock");
        let mut lock = MuktiLockfile::from_file(&lock_path)?;

        let mut updated = 0usize;
        for (name, source) in &manifest.dependencies {
            if let Some(filter) = target_name {
                if name != filter {
                    continue;
                }
            }
            let mut visited = HashSet::new();
            let (pkg, locked) =
                self.install_source_recursive(project_dir, source, &mut visited)?;
            lock.packages.insert(pkg.name, locked);
            updated += 1;
        }

        if target_name.is_some() && updated == 0 {
            return Err(MuktiError::Package {
                message: format!(
                    "Dependency '{}' is not declared in mukti.json",
                    target_name.unwrap_or_default()
                ),
            });
        }

        lock.to_file(&lock_path)?;
        Ok(updated)
    }

    pub fn list(&self, project_dir: Option<&Path>) -> Result<Vec<PackageManifest>> {
        let allowed: Option<HashSet<String>> = project_dir.and_then(|dir| {
            let mpath = dir.join("mukti.json");
            MuktiManifest::from_file(&mpath)
                .ok()
                .map(|m| m.dependencies.keys().cloned().collect())
        });

        let mut pkgs = Vec::new();
        if !self.store_dir.is_dir() {
            return Ok(pkgs);
        }

        for entry in std::fs::read_dir(&self.store_dir)
            .map_err(|e| MuktiError::io("Failed reading package store", e))?
            .flatten()
        {
            let pjson = entry.path().join("package.json");
            if pjson.is_file() {
                let pkg = PackageManifest::from_file(&pjson)?;
                if let Some(ref set) = allowed {
                    if !set.is_empty() && !set.contains(&pkg.name) {
                        continue;
                    }
                    if set.is_empty() {
                        continue;
                    }
                }
                pkgs.push(pkg);
            }
        }

        pkgs.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(pkgs)
    }

    pub fn info(&self, name: &str) -> Result<PackageManifest> {
        let dir = resolve_package_dir(name, Some(&self.store_dir), None).ok_or_else(|| {
            MuktiError::Package {
                message: format!("Package '{name}' is not installed"),
            }
        })?;
        PackageManifest::from_file(&dir.join("package.json"))
    }

    pub fn search(&self, query: &str) -> Result<Vec<RegistryEntry>> {
        Ok(search_store_and_registry(&self.store_dir, query))
    }

    pub fn resolve_plugin_script(
        &self,
        name: &str,
        project_dir: Option<&Path>,
    ) -> Result<PathBuf> {
        let pkg_dir =
            resolve_package_dir(name, Some(&self.store_dir), project_dir).ok_or_else(|| {
                MuktiError::Package {
                    message: format!("Plugin/package '{name}' is not installed"),
                }
            })?;
        let manifest = PackageManifest::from_file(&pkg_dir.join("package.json"))?;
        let main_script = pkg_dir.join(&manifest.main);
        if !main_script.is_file() {
            return Err(MuktiError::Package {
                message: format!(
                    "Entry script '{}' missing in package '{name}'",
                    manifest.main
                ),
            });
        }
        Ok(main_script)
    }

    fn install_source_recursive(
        &self,
        base_dir: &Path,
        raw_source: &str,
        visited: &mut HashSet<String>,
    ) -> Result<(PackageManifest, LockedPackage)> {
        let staging = TempDir::new().map_err(|e| MuktiError::io("Temp staging error", e))?;
        let staged_root = match classify_source(base_dir, raw_source) {
            PackageSource::LocalDir(src_dir) => {
                if !src_dir.is_dir() {
                    return Err(MuktiError::Package {
                        message: format!(
                            "Local package directory '{}' does not exist",
                            src_dir.display()
                        ),
                    });
                }
                let dest = staging.path().join("pkg");
                copy_dir_filtered(&src_dir, &dest)?;
                dest
            }
            PackageSource::ZipArchive(archive) => {
                let dest = staging.path().join("extracted");
                extract_archive(&archive, &dest)?;
                locate_package_root(&dest)?
            }
            PackageSource::GitRepo(url) => {
                let git_bin = find_executable(&["git"]).ok_or_else(|| MuktiError::Package {
                    message: "git executable is required to install Git packages".into(),
                })?;
                let dest = staging.path().join("git_repo");
                let mut clone_args = vec!["clone".to_string(), "-q".to_string()];
                if !url.starts_with("file://") {
                    clone_args.push("--depth".to_string());
                    clone_args.push("1".to_string());
                }
                clone_args.push(url.clone());
                clone_args.push(dest.to_string_lossy().into_owned());

                let out = run_subprocess(
                    &git_bin,
                    &clone_args,
                    &ProcessConfig {
                        timeout: Some(Duration::from_secs(120)),
                        stream: StreamMode::Buffered,
                        ..ProcessConfig::default()
                    },
                    None,
                )?;
                if out.exit_code != Some(0) {
                    return Err(MuktiError::Package {
                        message: format!("git clone failed for '{url}': {}", out.stderr.trim()),
                    });
                }
                dest
            }
            PackageSource::RegistryName(pkg_name) => {
                let existing = self.store_dir.join(&pkg_name);
                if existing.join("package.json").is_file() {
                    let pkg = PackageManifest::from_file(&existing.join("package.json"))?;
                    let main_hash = sha256_file(&existing.join(&pkg.main))?;
                    let locked = LockedPackage {
                        version: pkg.version.clone(),
                        source: raw_source.to_string(),
                        resolved_path: existing.display().to_string(),
                        integrity_sha256: main_hash,
                    };
                    return Ok((pkg, locked));
                }
                return Err(MuktiError::Package {
                    message: format!(
                        "Package '{pkg_name}' not found locally; specify a local path, .zip archive, github:owner/repo, or git URL"
                    ),
                });
            }
        };

        let pkg_json = staged_root.join("package.json");
        if !pkg_json.is_file() {
            return Err(MuktiError::Package {
                message: format!("Missing package.json in source '{raw_source}'"),
            });
        }

        let pkg = PackageManifest::from_file(&pkg_json)?;
        if pkg.name.trim().is_empty() {
            return Err(MuktiError::Package {
                message: "Package name in package.json cannot be empty".into(),
            });
        }
        let main_path = staged_root.join(&pkg.main);
        if !main_path.is_file() {
            return Err(MuktiError::Package {
                message: format!(
                    "Package '{}' main script '{}' does not exist",
                    pkg.name, pkg.main
                ),
            });
        }

        if !visited.insert(pkg.name.clone()) {
            let dest = self.store_dir.join(&pkg.name);
            let hash = sha256_file(&main_path)?;
            return Ok((
                pkg.clone(),
                LockedPackage {
                    version: pkg.version,
                    source: raw_source.to_string(),
                    resolved_path: dest.display().to_string(),
                    integrity_sha256: hash,
                },
            ));
        }

        std::fs::create_dir_all(&self.store_dir)
            .map_err(|e| MuktiError::io("Failed creating package store directory", e))?;
        let final_dir = self.store_dir.join(&pkg.name);
        if final_dir.exists() {
            std::fs::remove_dir_all(&final_dir)
                .map_err(|e| MuktiError::io("Failed replacing existing package", e))?;
        }
        copy_dir_filtered(&staged_root, &final_dir)?;

        for dep_src in pkg.dependencies.values() {
            let _ = self.install_source_recursive(&final_dir, dep_src, visited)?;
        }

        let integrity_sha256 = sha256_file(&final_dir.join(&pkg.main))?;
        let locked = LockedPackage {
            version: pkg.version.clone(),
            source: raw_source.to_string(),
            resolved_path: final_dir.display().to_string(),
            integrity_sha256,
        };
        Ok((pkg, locked))
    }
}

fn locate_package_root(extracted: &Path) -> Result<PathBuf> {
    if extracted.join("package.json").is_file() {
        return Ok(extracted.to_path_buf());
    }
    let subdirs: Vec<PathBuf> = std::fs::read_dir(extracted)
        .map_err(|e| MuktiError::io("Failed reading extracted archive", e))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    if subdirs.len() == 1 && subdirs[0].join("package.json").is_file() {
        return Ok(subdirs[0].clone());
    }

    Err(MuktiError::Package {
        message: "Archive does not contain a root package.json".into(),
    })
}

fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)
        .map_err(|e| MuktiError::io(format!("Failed creating '{}'", dst.display()), e))?;

    for entry in std::fs::read_dir(src)
        .map_err(|e| MuktiError::io(format!("Failed reading '{}'", src.display()), e))?
        .flatten()
    {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(name_str.as_ref(), ".git" | "target" | ".mukti") {
            continue;
        }

        let src_path = entry.path();
        let dst_path = dst.join(&name);
        if src_path.is_dir() {
            copy_dir_filtered(&src_path, &dst_path)?;
        } else if src_path.is_file() {
            std::fs::copy(&src_path, &dst_path)
                .map_err(|e| MuktiError::io("Failed copying package file", e))?;
        }
    }
    Ok(())
}
