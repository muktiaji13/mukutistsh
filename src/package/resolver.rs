use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageSource {
    LocalDir(PathBuf),
    ZipArchive(PathBuf),
    GitRepo(String),
    RegistryName(String),
}

pub fn default_package_store_dir() -> PathBuf {
    if let Ok(home) = std::env::var("MUKTI_HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join("packages");
        }
    }

    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            if !local_app_data.trim().is_empty() {
                return PathBuf::from(local_app_data)
                    .join("MukutistSh")
                    .join("packages");
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile)
                .join(".mukutistsh")
                .join("packages");
        }
        PathBuf::from(".mukutistsh").join("packages")
    }

    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("mukutistsh").join("packages");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("mukutistsh")
                    .join("packages");
            }
        }
        PathBuf::from(".mukutistsh").join("packages")
    }
}

pub fn classify_source(base_dir: &Path, raw: &str) -> PackageSource {
    let trimmed = raw.trim();

    if let Some(repo) = trimmed.strip_prefix("github:") {
        return PackageSource::GitRepo(format!("https://github.com/{repo}.git"));
    }
    if let Some(git_url) = trimmed.strip_prefix("git+") {
        return PackageSource::GitRepo(git_url.to_string());
    }
    if trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("ssh://")
        || trimmed.starts_with("git@")
        || trimmed.ends_with(".git")
    {
        return PackageSource::GitRepo(trimmed.to_string());
    }

    let path_str = trimmed.strip_prefix("file:").unwrap_or(trimmed);
    let candidate = {
        let p = Path::new(path_str);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            base_dir.join(p)
        }
    };

    if candidate.extension().and_then(|e| e.to_str()) == Some("zip") && candidate.is_file() {
        return PackageSource::ZipArchive(candidate);
    }
    if candidate.is_dir()
        || trimmed.starts_with("file:")
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with('/')
    {
        return PackageSource::LocalDir(candidate);
    }

    PackageSource::RegistryName(trimmed.to_string())
}

pub fn resolve_package_dir(
    name: &str,
    store_dir: Option<&Path>,
    project_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(proj) = project_dir {
        let local_pkg = proj.join(".mukti").join("packages").join(name);
        if local_pkg.join("package.json").is_file() {
            return Some(local_pkg);
        }
        let workspace_pkg = proj.join("packages").join(name);
        if workspace_pkg.join("package.json").is_file() {
            return Some(workspace_pkg);
        }
    }

    let default_store;
    let store = match store_dir {
        Some(s) => s,
        None => {
            default_store = default_package_store_dir();
            &default_store
        }
    };

    let global_pkg = store.join(name);
    if global_pkg.join("package.json").is_file() {
        Some(global_pkg)
    } else {
        None
    }
}
