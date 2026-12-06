use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use zip::ZipArchive;

use crate::error::{MuktiError, Result};
use crate::utilities::hashing::sha256_file;

#[derive(Debug, Clone)]
pub struct FileAnalysis {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub detected_kind: String,
    pub is_binary: bool,
    pub line_count: Option<usize>,
    pub archive_entries: Option<usize>,
    pub archive_uncompressed_bytes: Option<u64>,
}

pub fn analyze_path(path: &Path) -> Result<FileAnalysis> {
    let meta = std::fs::metadata(path).map_err(|e| {
        MuktiError::io(
            format!("Failed reading metadata for '{}'", path.display()),
            e,
        )
    })?;
    if !meta.is_file() {
        return Err(MuktiError::Utility {
            message: format!("'{}' is not a regular file", path.display()),
        });
    }

    let size_bytes = meta.len();
    let sha256 = sha256_file(path)?;

    let mut header = [0u8; 512];
    let head_len = {
        let mut f = File::open(path)
            .map_err(|e| MuktiError::io("Failed opening file for analysis", e))?;
        f.read(&mut header)
            .map_err(|e| MuktiError::io("Failed reading file header", e))?
    };
    let sample = &header[..head_len];

    let is_zip = sample.starts_with(b"PK\x03\x04") || sample.starts_with(b"PK\x05\x06");
    let detected_kind = detect_magic(sample, path);
    let is_binary = is_zip || sample.contains(&0);

    let line_count = if !is_binary {
        let f = File::open(path)
            .map_err(|e| MuktiError::io("Failed opening text file for line count", e))?;
        let reader = BufReader::new(f);
        Some(reader.lines().count())
    } else {
        None
    };

    let (archive_entries, archive_uncompressed_bytes) = if is_zip {
        let f = File::open(path)
            .map_err(|e| MuktiError::io("Failed opening zip archive", e))?;
        if let Ok(mut zip) = ZipArchive::new(f) {
            let mut total_uncompressed = 0u64;
            let mut file_entries = 0usize;
            for idx in 0..zip.len() {
                if let Ok(entry) = zip.by_index(idx) {
                    if !entry.is_dir() {
                        file_entries += 1;
                        total_uncompressed += entry.size();
                    }
                }
            }
            (Some(file_entries), Some(total_uncompressed))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    Ok(FileAnalysis {
        path: path.display().to_string(),
        size_bytes,
        sha256,
        detected_kind,
        is_binary,
        line_count,
        archive_entries,
        archive_uncompressed_bytes,
    })
}

fn detect_magic(sample: &[u8], path: &Path) -> String {
    if sample.starts_with(b"PK\x03\x04") || sample.starts_with(b"PK\x05\x06") {
        "ZIP archive".into()
    } else if sample.starts_with(b"\x89PNG\r\n\x1a\n") {
        "PNG image".into()
    } else if sample.starts_with(b"\xff\xd8\xff") {
        "JPEG image".into()
    } else if sample.len() >= 12 && &sample[0..4] == b"RIFF" && &sample[8..12] == b"WEBP" {
        "WebP image".into()
    } else if sample.starts_with(b"\x7fELF") {
        "ELF executable/library".into()
    } else if sample.starts_with(b"MZ") {
        "PE/Windows executable".into()
    } else if sample.starts_with(b"%PDF-") {
        "PDF document".into()
    } else if path.extension().and_then(|e| e.to_str()) == Some("mkti") {
        "MukutistSh script (.mkti)".into()
    } else if path.extension().and_then(|e| e.to_str()) == Some("json") {
        "JSON document".into()
    } else if sample.contains(&0) {
        "Binary data".into()
    } else {
        "UTF-8 / plain text".into()
    }
}
