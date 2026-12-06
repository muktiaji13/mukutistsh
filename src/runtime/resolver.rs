use std::path::{Path, PathBuf};

use crate::error::{MuktiError, Result};
use crate::script::block::Language;

#[derive(Debug, Clone)]
pub struct RuntimeSpec {
    pub language: Language,
    pub executable: PathBuf,
}

pub fn candidate_executables(language: Language) -> &'static [&'static str] {
    match language {
        Language::Python => &["python3", "python"],
        Language::Node => &["node", "nodejs"],
        Language::TypeScript => &["bun", "tsx", "node"],
        Language::Rust => &["rustc"],
        Language::C => &["gcc", "clang", "cc"],
        Language::Cpp => &["g++", "clang++", "c++"],
        Language::Go => &["go"],
        Language::Nim => &["nim"],
        Language::Shell => &["bash", "sh"],
        Language::PowerShell => &["pwsh", "powershell"],
        Language::Sql => &["sqlite3"],
        Language::Lua => &["luajit", "lua", "lua5.4", "lua5.3", "lua5.1"],
        Language::Php => &["php"],
    }
}

/// Resolve the runtime/compiler binary for a single language on `PATH`.
pub fn resolve_runtime(language: Language) -> Result<RuntimeSpec> {
    let candidates = candidate_executables(language);
    if let Some(executable) = find_executable(candidates) {
        Ok(RuntimeSpec {
            language,
            executable,
        })
    } else {
        Err(MuktiError::RuntimeNotFound {
            language: language.display_name().to_string(),
            candidates: candidates.iter().map(|s| (*s).to_string()).collect(),
        })
    }
}

/// Lazily resolve runtimes only for the languages required by a script.
pub fn resolve_all_required(languages: &[Language]) -> Result<Vec<RuntimeSpec>> {
    languages.iter().copied().map(resolve_runtime).collect()
}

pub fn find_executable(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for &name in candidates {
            if let Some(found) = check_candidate_in_dir(&dir, name) {
                return Some(found);
            }
        }
    }
    None
}

fn check_candidate_in_dir(dir: &Path, name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into());
        for ext in pathext.split(';') {
            let ext = ext.trim();
            if ext.is_empty() {
                continue;
            }
            let with_ext = dir.join(format!("{name}{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let candidate = dir.join(name);
        let meta = std::fs::metadata(&candidate).ok()?;
        if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
            Some(candidate)
        } else {
            None
        }
    }
}
