use std::path::Path;

use crate::error::{MuktiError, Result};

/// Parse `.env` formatted text (`KEY=VALUE`, `export KEY="VALUE"`, `# comments`).
pub fn parse_dotenv(raw: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body = trimmed
            .strip_prefix("export ")
            .map(str::trim_start)
            .unwrap_or(trimmed);

        let Some((raw_key, raw_val)) = body.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }

        let val_trimmed = raw_val.trim();
        let value = if val_trimmed.starts_with('"') && val_trimmed.ends_with('"') && val_trimmed.len() >= 2 {
            val_trimmed[1..val_trimmed.len() - 1]
                .replace("\\n", "\n")
                .replace("\\r", "\r")
                .replace("\\t", "\t")
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        } else if val_trimmed.starts_with('\'') && val_trimmed.ends_with('\'') && val_trimmed.len() >= 2 {
            val_trimmed[1..val_trimmed.len() - 1].to_string()
        } else {
            // Strip trailing inline ` # comment` on unquoted values
            match val_trimmed.find(" #") {
                Some(idx) => val_trimmed[..idx].trim_end().to_string(),
                None => val_trimmed.to_string(),
            }
        };

        pairs.push((key.to_string(), value));
    }

    pairs
}

pub fn load_dotenv_file(path: &Path) -> Result<Vec<(String, String)>> {
    let raw = std::fs::read_to_string(path).map_err(|e| {
        MuktiError::io(format!("Failed reading env file '{}'", path.display()), e)
    })?;
    Ok(parse_dotenv(&raw))
}
