use std::collections::HashSet;
use std::path::Path;

use crate::error::{MuktiError, Result};
use crate::package::manifest::PackageManifest;
use crate::package::resolver::resolve_package_dir;
use crate::script::block::{Language, ScriptBlock};

/// Parse a `.mkti` script into ordered language blocks delimited by `@<lang>` and `@end`.
pub fn parse_script(source: &str) -> Result<Vec<ScriptBlock>> {
    parse_script_with_imports(source, None, None)
}

/// Parse a `.mkti` script while resolving `@import <package>` directives against installed packages.
pub fn parse_script_with_imports(
    source: &str,
    store_dir: Option<&Path>,
    project_dir: Option<&Path>,
) -> Result<Vec<ScriptBlock>> {
    let mut visited = HashSet::new();
    let mut blocks = Vec::new();
    parse_into(source, store_dir, project_dir, &mut visited, &mut blocks)?;
    for (idx, blk) in blocks.iter_mut().enumerate() {
        blk.index = idx;
    }
    Ok(blocks)
}

fn parse_into(
    source: &str,
    store_dir: Option<&Path>,
    project_dir: Option<&Path>,
    visited: &mut HashSet<String>,
    blocks: &mut Vec<ScriptBlock>,
) -> Result<()> {
    let mut current: Option<(Language, usize, Vec<String>)> = None;

    for (idx, raw_line) in source.split('\n').enumerate() {
        let line_no = idx + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);

        if let Some((lang, start_line, ref mut lines)) = current {
            if line.trim() == "@end" {
                let code = lines.join("\n");
                let _ = current.take();
                blocks.push(ScriptBlock {
                    index: blocks.len(),
                    language: lang,
                    code,
                    start_line,
                    end_line: line_no,
                });
            } else {
                lines.push(line.to_string());
            }
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//") {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix('@') {
            let token_end = rest
                .find(|c: char| c.is_whitespace() || c == '{')
                .unwrap_or(rest.len());
            let tag = &rest[..token_end];
            let trailing = rest[token_end..].trim();

            if tag.eq_ignore_ascii_case("end") {
                return Err(MuktiError::Parse {
                    line: line_no,
                    message: "Unexpected '@end' outside of a language block".into(),
                });
            }

            if tag.eq_ignore_ascii_case("import") {
                let pkg_name = trailing
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .split("//")
                    .next()
                    .unwrap_or("")
                    .trim();
                if pkg_name.is_empty() {
                    return Err(MuktiError::Parse {
                        line: line_no,
                        message: "Expected package name after '@import'".into(),
                    });
                }
                if !visited.insert(pkg_name.to_string()) {
                    return Err(MuktiError::Package {
                        message: format!("Circular '@import {pkg_name}' detected"),
                    });
                }
                let pkg_dir =
                    resolve_package_dir(pkg_name, store_dir, project_dir).ok_or_else(|| {
                        MuktiError::Package {
                            message: format!(
                                "Imported package '{pkg_name}' (line {line_no}) is not installed"
                            ),
                        }
                    })?;
                let pkg_manifest = PackageManifest::from_file(&pkg_dir.join("package.json"))?;
                let entry_path = pkg_dir.join(&pkg_manifest.main);
                let imported_src = std::fs::read_to_string(&entry_path).map_err(|e| {
                    MuktiError::io(
                        format!("Failed reading imported script '{}'", entry_path.display()),
                        e,
                    )
                })?;
                parse_into(&imported_src, store_dir, project_dir, visited, blocks)?;
                visited.remove(pkg_name);
                continue;
            }

            if tag.is_empty() {
                return Err(MuktiError::Parse {
                    line: line_no,
                    message: "Expected language name after '@'".into(),
                });
            }

            let lang = Language::from_alias(tag).ok_or_else(|| MuktiError::Parse {
                line: line_no,
                message: format!("Unknown language '@{tag}'"),
            })?;

            if trailing.starts_with('{') {
                return Err(MuktiError::Parse {
                    line: line_no,
                    message: format!(
                        "Brace block syntax '@{tag} {{' is not used; place '@{tag}' on its own line and close the block with '@end'"
                    ),
                });
            }

            if !trailing.is_empty() && !trailing.starts_with('#') && !trailing.starts_with("//") {
                return Err(MuktiError::Parse {
                    line: line_no,
                    message: format!(
                        "Unexpected trailing tokens '{trailing}' on '@{tag}' block header"
                    ),
                });
            }

            current = Some((lang, line_no, Vec::new()));
            continue;
        }

        return Err(MuktiError::Parse {
            line: line_no,
            message: "Unexpected content outside language block (expected '@<lang>' or comment)"
                .into(),
        });
    }

    if let Some((lang, start_line, _)) = current {
        return Err(MuktiError::Parse {
            line: start_line,
            message: format!("Unclosed '@{lang}' block (missing '@end')"),
        });
    }

    Ok(())
}
