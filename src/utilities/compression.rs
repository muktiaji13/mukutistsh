use std::fs::File;
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressStats {
    pub files_added: usize,
    pub output_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractStats {
    pub files_extracted: usize,
}

pub fn compress_path(input: &Path, output: &Path) -> Result<CompressStats> {
    if !input.exists() {
        return Err(MuktiError::Utility {
            message: format!("Input path '{}' does not exist", input.display()),
        });
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| MuktiError::io("Failed to create output parent directory", e))?;
        }
    }

    let file = File::create(output).map_err(|e| {
        MuktiError::io(format!("Failed to create archive '{}'", output.display()), e)
    })?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut files_added = 0usize;
    if input.is_file() {
        let name = input
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| MuktiError::Utility {
                message: "Invalid input file name".into(),
            })?;
        add_file_to_zip(&mut writer, input, name, options)?;
        files_added = 1;
    } else if input.is_dir() {
        add_dir_recursive(&mut writer, input, input, options, &mut files_added)?;
    }

    let finished = writer.finish()?;
    drop(finished);

    let output_bytes = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    Ok(CompressStats {
        files_added,
        output_bytes,
    })
}

fn add_dir_recursive(
    writer: &mut ZipWriter<File>,
    root: &Path,
    current: &Path,
    options: SimpleFileOptions,
    count: &mut usize,
) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(current)
        .map_err(|e| MuktiError::io("Failed to read directory", e))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.path());

    for entry in entries {
        let path = entry.path();
        let rel = path.strip_prefix(root).map_err(|e| MuktiError::Utility {
            message: format!("Failed to compute relative path: {e}"),
        })?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");

        if path.is_dir() {
            writer.add_directory(format!("{rel_str}/"), options)?;
            add_dir_recursive(writer, root, &path, options, count)?;
        } else if path.is_file() {
            add_file_to_zip(writer, &path, &rel_str, options)?;
            *count += 1;
        }
    }
    Ok(())
}

fn add_file_to_zip(
    writer: &mut ZipWriter<File>,
    src_path: &Path,
    archive_name: &str,
    options: SimpleFileOptions,
) -> Result<()> {
    writer.start_file(archive_name, options)?;
    let mut f = File::open(src_path).map_err(|e| {
        MuktiError::io(
            format!("Failed to open file '{}' for compression", src_path.display()),
            e,
        )
    })?;
    std::io::copy(&mut f, writer)
        .map_err(|e| MuktiError::io("Failed writing file into zip archive", e))?;
    Ok(())
}

pub fn extract_archive(archive: &Path, dest: &Path) -> Result<ExtractStats> {
    let file = File::open(archive).map_err(|e| {
        MuktiError::io(format!("Failed to open archive '{}'", archive.display()), e)
    })?;
    let mut zip = ZipArchive::new(file)?;
    std::fs::create_dir_all(dest).map_err(|e| {
        MuktiError::io(
            format!("Failed to create extract destination '{}'", dest.display()),
            e,
        )
    })?;

    let mut files_extracted = 0usize;
    for idx in 0..zip.len() {
        let mut entry = zip.by_index(idx)?;
        let safe_rel = entry.enclosed_name().ok_or_else(|| MuktiError::Utility {
            message: format!("Unsafe archive entry path rejected: '{}'", entry.name()),
        })?;

        let out_path = dest.join(safe_rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| MuktiError::io("Failed to create extracted directory", e))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| MuktiError::io("Failed to create parent directory", e))?;
            }
            let mut out_file = File::create(&out_path)
                .map_err(|e| MuktiError::io("Failed to create extracted file", e))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| MuktiError::io("Failed to write extracted file", e))?;
            files_extracted += 1;
        }
    }

    Ok(ExtractStats { files_extracted })
}
