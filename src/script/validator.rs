use crate::error::{MuktiError, Result};
use crate::script::block::{Language, ScriptBlock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub block_count: usize,
    pub languages: Vec<Language>,
    pub warnings: Vec<String>,
}

/// Validate parsed `.mkti` blocks and gather unique required languages.
pub fn validate_script(blocks: &[ScriptBlock]) -> Result<ValidationReport> {
    if blocks.is_empty() {
        return Err(MuktiError::Validation {
            message: "Script contains no language blocks".into(),
        });
    }

    let mut languages = Vec::new();
    let mut warnings = Vec::new();

    for block in blocks {
        if block.code.trim().is_empty() {
            return Err(MuktiError::Validation {
                message: format!(
                    "{} block #{} (line {}) is empty",
                    block.language.display_name(),
                    block.index,
                    block.start_line
                ),
            });
        }

        if !languages.contains(&block.language) {
            languages.push(block.language);
        }

        if matches!(
            block.language,
            Language::Rust | Language::C | Language::Cpp | Language::Go
        ) && !block.code.contains("main")
        {
            warnings.push(format!(
                "{} block #{} (line {}) may be missing a 'main' entry point",
                block.language.display_name(),
                block.index,
                block.start_line
            ));
        }
    }

    Ok(ValidationReport {
        block_count: blocks.len(),
        languages,
        warnings,
    })
}
