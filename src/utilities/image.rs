use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::FilterType;
use image::{GenericImageView, ImageEncoder, ImageFormat, ImageReader};

use crate::error::{MuktiError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageMeta {
    pub width: u32,
    pub height: u32,
    pub color_type: String,
    pub format: String,
    pub file_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageCompressStats {
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub width: u32,
    pub height: u32,
}

pub fn inspect_image(path: &Path) -> Result<ImageMeta> {
    let reader = ImageReader::open(path)
        .map_err(|e| MuktiError::io(format!("Failed to open image '{}'", path.display()), e))?
        .with_guessed_format()
        .map_err(|e| MuktiError::io("Failed reading image header", e))?;

    let fmt = reader
        .format()
        .map(|f| format!("{f:?}"))
        .unwrap_or_else(|| "Unknown".to_string());
    let img = reader.decode()?;
    let (width, height) = img.dimensions();
    let color_type = format!("{:?}", img.color());
    let file_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    Ok(ImageMeta {
        width,
        height,
        color_type,
        format: fmt,
        file_bytes,
    })
}

pub fn resize_image(
    input: &Path,
    output: &Path,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<ImageMeta> {
    if width.unwrap_or(0) == 0 && height.unwrap_or(0) == 0 {
        return Err(MuktiError::Utility {
            message: "At least one of --width or --height (> 0) must be provided".into(),
        });
    }

    let img = image::open(input)?;
    let (orig_w, orig_h) = img.dimensions();

    let (target_w, target_h) = match (width, height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w, h),
        (Some(w), _) if w > 0 => {
            let h = ((orig_h as u64 * w as u64) / orig_w.max(1) as u64).max(1) as u32;
            (w, h)
        }
        (_, Some(h)) if h > 0 => {
            let w = ((orig_w as u64 * h as u64) / orig_h.max(1) as u64).max(1) as u32;
            (w, h)
        }
        _ => unreachable!(),
    };

    ensure_parent_dir(output)?;
    let resized = img.resize_exact(target_w, target_h, FilterType::Lanczos3);
    let fmt = ImageFormat::from_path(output).unwrap_or(ImageFormat::Png);
    resized.save_with_format(output, fmt)?;
    inspect_image(output)
}

pub fn compress_image(input: &Path, output: &Path, quality: u8) -> Result<ImageCompressStats> {
    let input_bytes = std::fs::metadata(input)
        .map_err(|e| MuktiError::io(format!("Failed reading '{}'", input.display()), e))?
        .len();
    let img = image::open(input)?;
    let (width, height) = img.dimensions();

    ensure_parent_dir(output)?;
    let fmt = ImageFormat::from_path(output)
        .or_else(|_| ImageFormat::from_path(input))
        .unwrap_or(ImageFormat::Png);

    match fmt {
        ImageFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let file = File::create(output)
                .map_err(|e| MuktiError::io("Failed creating output JPEG", e))?;
            let mut writer = BufWriter::new(file);
            let encoder = JpegEncoder::new_with_quality(&mut writer, quality.clamp(1, 100));
            encoder.write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )?;
        }
        ImageFormat::Png => {
            let file = File::create(output)
                .map_err(|e| MuktiError::io("Failed creating output PNG", e))?;
            let writer = BufWriter::new(file);
            let encoder =
                PngEncoder::new_with_quality(writer, CompressionType::Best, PngFilterType::Adaptive);
            img.write_with_encoder(encoder)?;
        }
        other => {
            img.save_with_format(output, other)?;
        }
    }

    let output_bytes = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    Ok(ImageCompressStats {
        input_bytes,
        output_bytes,
        width,
        height,
    })
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| MuktiError::io("Failed creating output directory", e))?;
        }
    }
    Ok(())
}
