use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

#[derive(Debug, Clone)]
pub struct EmbeddedAsset {
    pub data_uri: String,
    pub intrinsic_size: Option<(u32, u32)>,
}

pub fn load_asset_as_data_uri(path: &Path) -> Result<EmbeddedAsset> {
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

    let encoded = STANDARD.encode(bytes);
    Ok(EmbeddedAsset {
        data_uri: format!("data:{mime};base64,{encoded}"),
        intrinsic_size,
    })
}
