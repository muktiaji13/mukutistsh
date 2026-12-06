use std::path::Path;

use crate::error::{MuktiError, Result};

pub fn validate_json_str(raw: &str) -> Result<()> {
    let _: serde_json::Value = serde_json::from_str(raw)?;
    Ok(())
}

pub fn format_json_str(raw: &str, compact: bool) -> Result<String> {
    let value: serde_json::Value = serde_json::from_str(raw)?;
    let out = if compact {
        serde_json::to_string(&value)?
    } else {
        serde_json::to_string_pretty(&value)?
    };
    Ok(out)
}

pub fn validate_json_file(path: &Path) -> Result<()> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        MuktiError::io(format!("Failed to read JSON file '{}'", path.display()), e)
    })?;
    validate_json_str(&raw)
}

pub fn format_json_file(path: &Path, in_place: bool, compact: bool) -> Result<String> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        MuktiError::io(format!("Failed to read JSON file '{}'", path.display()), e)
    })?;
    let formatted = format_json_str(&raw, compact)?;
    if in_place {
        std::fs::write(path, format!("{formatted}\n")).map_err(|e| {
            MuktiError::io(format!("Failed to write JSON file '{}'", path.display()), e)
        })?;
    }
    Ok(formatted)
}
