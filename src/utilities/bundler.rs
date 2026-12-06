use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{MuktiError, Result};
use crate::script::block::ScriptBlock;

const BUNDLE_MAGIC: &[u8; 8] = b"MKTIBND2";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct BundleMeta {
    app_name: String,
    script_source: String,
    precompiled_indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedBundle {
    pub app_name: String,
    pub script_source: String,
    pub precompiled_bins: BTreeMap<usize, Vec<u8>>,
}

/// Flatten resolved `ScriptBlock`s (including `@import`ed blocks) back into canonical `.mkti` text.
pub fn blocks_to_canonical_source(blocks: &[ScriptBlock]) -> String {
    let mut out = String::new();
    for b in blocks {
        out.push('@');
        out.push_str(b.language.canonical_name());
        out.push('\n');
        out.push_str(&b.code);
        if !b.code.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("@end\n\n");
    }
    out
}

pub fn create_bundle_from_exe(
    base_exe: &Path,
    app_name: &str,
    script_source: &str,
    output_bin: &Path,
) -> Result<u64> {
    create_bundle_with_bins(base_exe, app_name, script_source, &BTreeMap::new(), output_bin)
}

/// Create a standalone native executable with Deflate-compressed script + optional precompiled block binaries.
pub fn create_bundle_with_bins(
    base_exe: &Path,
    app_name: &str,
    script_source: &str,
    precompiled_bins: &BTreeMap<usize, Vec<u8>>,
    output_bin: &Path,
) -> Result<u64> {
    if let Some(parent) = output_bin.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| MuktiError::io("Failed creating bundle output directory", e))?;
        }
    }

    let mut exe_bytes = std::fs::read(base_exe).map_err(|e| {
        MuktiError::io(
            format!("Failed reading base executable '{}'", base_exe.display()),
            e,
        )
    })?;
    if let Some(base_end) = find_trailer_offset(&exe_bytes) {
        exe_bytes.truncate(base_end);
    }

    let payload = encode_zip_payload(app_name, script_source, precompiled_bins)?;
    let payload_len = (payload.len() as u64).to_le_bytes();

    let mut out = File::create(output_bin).map_err(|e| {
        MuktiError::io(
            format!("Failed creating bundled executable '{}'", output_bin.display()),
            e,
        )
    })?;
    out.write_all(&exe_bytes)
        .map_err(|e| MuktiError::io("Failed writing base binary bytes", e))?;
    out.write_all(&payload)
        .map_err(|e| MuktiError::io("Failed writing embedded zip payload", e))?;
    out.write_all(&payload_len)
        .map_err(|e| MuktiError::io("Failed writing bundle length footer", e))?;
    out.write_all(BUNDLE_MAGIC)
        .map_err(|e| MuktiError::io("Failed writing bundle magic footer", e))?;
    out.flush()
        .map_err(|e| MuktiError::io("Failed flushing bundled binary", e))?;
    drop(out);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(output_bin, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| MuktiError::io("Failed setting executable permissions on bundle", e))?;
    }

    let total_size = std::fs::metadata(output_bin).map(|m| m.len()).unwrap_or(0);
    Ok(total_size)
}

fn encode_zip_payload(
    app_name: &str,
    script_source: &str,
    precompiled_bins: &BTreeMap<usize, Vec<u8>>,
) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let meta = BundleMeta {
            app_name: app_name.to_string(),
            script_source: script_source.to_string(),
            precompiled_indices: precompiled_bins.keys().copied().collect(),
        };
        let meta_bytes = serde_json::to_vec(&meta)?;
        writer.start_file("bundle.json", opts)?;
        writer
            .write_all(&meta_bytes)
            .map_err(|e| MuktiError::io("Failed writing bundle.json into zip", e))?;

        for (&idx, bin_bytes) in precompiled_bins {
            writer.start_file(format!("bins/block_{idx}"), opts)?;
            writer
                .write_all(bin_bytes)
                .map_err(|e| MuktiError::io("Failed writing precompiled binary into zip", e))?;
        }
        writer.finish()?;
    }
    Ok(cursor.into_inner())
}

fn decode_zip_payload(buf: &[u8]) -> Result<EmbeddedBundle> {
    let cursor = Cursor::new(buf);
    let mut archive = ZipArchive::new(cursor)?;

    let meta: BundleMeta = {
        let mut meta_entry = archive.by_name("bundle.json")?;
        let mut raw = Vec::new();
        meta_entry
            .read_to_end(&mut raw)
            .map_err(|e| MuktiError::io("Failed reading bundle.json from zip", e))?;
        serde_json::from_slice(&raw)?
    };

    let mut precompiled_bins = BTreeMap::new();
    for idx in meta.precompiled_indices {
        let entry_name = format!("bins/block_{idx}");
        let mut bin_entry = archive.by_name(&entry_name)?;
        let mut bytes = Vec::new();
        bin_entry
            .read_to_end(&mut bytes)
            .map_err(|e| MuktiError::io("Failed reading precompiled binary from zip", e))?;
        precompiled_bins.insert(idx, bytes);
    }

    Ok(EmbeddedBundle {
        app_name: meta.app_name,
        script_source: meta.script_source,
        precompiled_bins,
    })
}

fn find_trailer_offset(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 16 {
        return None;
    }
    let magic_start = bytes.len() - 8;
    if &bytes[magic_start..] != BUNDLE_MAGIC {
        return None;
    }
    let len_bytes: [u8; 8] = bytes[magic_start - 8..magic_start].try_into().ok()?;
    let payload_len = u64::from_le_bytes(len_bytes) as usize;
    let footer_and_payload = payload_len.checked_add(16)?;
    bytes.len().checked_sub(footer_and_payload)
}

/// Inspect a binary file for an `MKTIBND2` self-contained bundle trailer.
pub fn extract_bundle_from_file(exe_path: &Path) -> Result<Option<EmbeddedBundle>> {
    let mut f = match File::open(exe_path) {
        Ok(file) => file,
        Err(_) => return Ok(None),
    };
    let file_len = f
        .metadata()
        .map_err(|e| MuktiError::io("Failed reading executable metadata", e))?
        .len();
    if file_len < 16 {
        return Ok(None);
    }

    f.seek(SeekFrom::End(-16))
        .map_err(|e| MuktiError::io("Failed seeking executable footer", e))?;
    let mut footer = [0u8; 16];
    f.read_exact(&mut footer)
        .map_err(|e| MuktiError::io("Failed reading executable footer", e))?;

    if &footer[8..16] != BUNDLE_MAGIC {
        return Ok(None);
    }

    let len_bytes: [u8; 8] = footer[0..8].try_into().expect("8-byte slice");
    let payload_len = u64::from_le_bytes(len_bytes);
    if payload_len + 16 > file_len {
        return Ok(None);
    }

    let payload_offset = file_len - 16 - payload_len;
    f.seek(SeekFrom::Start(payload_offset))
        .map_err(|e| MuktiError::io("Failed seeking bundle payload", e))?;
    let mut buf = vec![0u8; payload_len as usize];
    f.read_exact(&mut buf)
        .map_err(|e| MuktiError::io("Failed reading bundle payload", e))?;

    let bundle = decode_zip_payload(&buf)?;
    Ok(Some(bundle))
}

pub fn detect_current_exe_bundle() -> Option<EmbeddedBundle> {
    if std::env::var_os("MUKTI_BYPASS_BUNDLE").is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    extract_bundle_from_file(&exe).ok().flatten()
}
