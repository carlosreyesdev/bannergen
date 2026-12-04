use std::fs;
use std::io::Cursor;
use std::path::Path;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::ImageFormat;
use image::imageops::FilterType;

#[derive(Debug, Clone)]
pub struct EmbeddedAsset {
    pub data_uri: String,
    pub intrinsic_size: Option<(u32, u32)>,
}

pub fn load_asset_as_data_uri(path: &Path) -> Result<EmbeddedAsset> {
    load_asset_as_data_uri_resized(path, None, "cover")
}

/// Load an image asset as a base64 data URI.
///
/// For raster formats (`png`, `jpg`, `jpeg`, `webp`), when `target_px` is provided and the
/// source image is substantially larger than the target slot in pixels, pre-downsample it with
/// `Lanczos3` before embedding. This avoids `tiny-skia`'s single-pass bicubic downscaling
/// without mipmaps, which otherwise introduces aliasing or softness on large photos/logos.
///
/// `intrinsic_size` always reports the original source image dimensions so `LOW_RES_ASSET`
/// diagnostics remain accurate.
pub fn load_asset_as_data_uri_resized(
    path: &Path,
    target_px: Option<(u32, u32)>,
    fit: &str,
) -> Result<EmbeddedAsset> {
    let bytes =
        fs::read(path).with_context(|| format!("Failed to read asset file: {}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (mime, intrinsic_size) = match ext.as_str() {
        "svg" => ("image/svg+xml", None),
        "png" => ("image/png", image::image_dimensions(path).ok()),
        "jpg" | "jpeg" => ("image/jpeg", image::image_dimensions(path).ok()),
        "webp" => ("image/webp", image::image_dimensions(path).ok()),
        other => bail!(
            "Unsupported asset format '.{other}' for '{}' (supported: svg, png, jpg, jpeg, webp)",
            path.display()
        ),
    };

    if mime != "image/svg+xml"
        && let (Some((tw, th)), Some((iw, ih))) = (target_px, intrinsic_size)
        && tw > 0
        && th > 0
        && iw > 0
        && ih > 0
        && let Some((new_w, new_h)) = compute_downsample_size(iw, ih, tw, th, fit)
        && let Ok(img) = image::load_from_memory(&bytes)
    {
        let rgba = img.to_rgba8();
        let resized = image::imageops::resize(&rgba, new_w, new_h, FilterType::Lanczos3);
        let mut png_buf = Cursor::new(Vec::new());
        if resized.write_to(&mut png_buf, ImageFormat::Png).is_ok() {
            let encoded = STANDARD.encode(png_buf.into_inner());
            return Ok(EmbeddedAsset {
                data_uri: format!("data:image/png;base64,{encoded}"),
                intrinsic_size,
            });
        }
    }

    let encoded = STANDARD.encode(bytes);
    Ok(EmbeddedAsset {
        data_uri: format!("data:{mime};base64,{encoded}"),
        intrinsic_size,
    })
}

/// Compute high-quality pre-downsampling dimensions when the source image exceeds the target
/// slot by >20%. Returns `None` if no downsampling is beneficial (never upscales).
fn compute_downsample_size(
    src_w: u32,
    src_h: u32,
    target_w: u32,
    target_h: u32,
    fit: &str,
) -> Option<(u32, u32)> {
    let sw = src_w as f32;
    let sh = src_h as f32;
    let tw = target_w as f32;
    let th = target_h as f32;

    let (new_w, new_h) = match fit {
        "stretch" => (tw.min(sw).round().max(1.0), th.min(sh).round().max(1.0)),
        "contain" => {
            let scale = (tw / sw).min(th / sh);
            if scale >= 1.0 {
                return None;
            }
            ((sw * scale).round().max(1.0), (sh * scale).round().max(1.0))
        }
        // "cover" (default): keep aspect ratio so the resized image still fully covers target_w x target_h
        _ => {
            let scale = (tw / sw).max(th / sh);
            if scale >= 1.0 {
                return None;
            }
            ((sw * scale).round().max(1.0), (sh * scale).round().max(1.0))
        }
    };

    let nw = new_w as u32;
    let nh = new_h as u32;
    // Only pre-downsample when reducing by >20% on at least one axis
    if (src_w as f32) > (nw as f32) * 1.2 || (src_h as f32) > (nh as f32) * 1.2 {
        Some((nw, nh))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_preserves_aspect_and_never_upscales() {
        // Large 2000x1000 cover image into 200x200 slot -> 400x200 (still covers 200x200)
        assert_eq!(
            compute_downsample_size(2000, 1000, 200, 200, "cover"),
            Some((400, 200))
        );
        // Large 2000x1000 contain image into 200x200 slot -> 200x100
        assert_eq!(
            compute_downsample_size(2000, 1000, 200, 200, "contain"),
            Some((200, 100))
        );
        // Already close to target (220x220 for 200x200) -> no resample
        assert_eq!(compute_downsample_size(220, 220, 200, 200, "cover"), None);
        // Smaller than target -> never upscale
        assert_eq!(compute_downsample_size(100, 100, 200, 200, "cover"), None);
    }
}
