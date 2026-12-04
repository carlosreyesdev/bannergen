use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::brand::{FontStyle, LoadedBrand};

pub const NOTO_SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
pub const NOTO_SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/NotoSans-Bold.ttf");
pub const FIRA_CODE_REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraCode-Regular.ttf");

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FontSyncEntry {
    pub family: String,
    pub weight: u16,
    #[serde(default)]
    pub style: FontStyle,
    pub path: PathBuf,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FontSyncReport {
    pub cache_dir: PathBuf,
    pub synced: Vec<FontSyncEntry>,
    pub warnings: Vec<String>,
}

pub fn font_cache_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("BANNERGEN_CACHE_DIR") {
        return PathBuf::from(custom).join("fonts");
    }
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("bannergen")
        .join("fonts")
}

pub fn is_offline_env() -> bool {
    matches!(
        std::env::var("BANNERGEN_OFFLINE").ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes")
    )
}

fn slugify_family(family: &str) -> String {
    family
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn encode_google_family(family: &str) -> String {
    family.split_whitespace().collect::<Vec<_>>().join("+")
}

pub fn extract_ttf_url_from_css(css: &str) -> Option<String> {
    let mut rest = css;
    while let Some(idx) = rest.find("url(") {
        let after = &rest[idx + 4..];
        let end = after.find(')')?;
        let candidate = after[..end].trim().trim_matches(|c| c == '\'' || c == '"');
        if candidate.starts_with("https://")
            && (candidate.ends_with(".ttf") || candidate.ends_with(".otf"))
        {
            return Some(candidate.to_string());
        }
        rest = &after[end + 1..];
    }
    None
}

fn is_valid_sfnt(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    matches!(
        &bytes[0..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"ttcf"
    )
}

pub fn build_google_fonts_css_url(family: &str, weight: u16, style: FontStyle) -> String {
    let encoded = encode_google_family(family);
    match style {
        FontStyle::Normal => {
            format!("https://fonts.googleapis.com/css2?family={encoded}:wght@{weight}&display=swap")
        }
        FontStyle::Italic => format!(
            "https://fonts.googleapis.com/css2?family={encoded}:ital,wght@1,{weight}&display=swap"
        ),
    }
}

fn cache_filename(slug: &str, weight: u16, style: FontStyle) -> String {
    match style {
        FontStyle::Normal => format!("{slug}-{weight}.ttf"),
        FontStyle::Italic => format!("{slug}-{weight}-italic.ttf"),
    }
}

pub fn fetch_google_font_to_cache(
    family: &str,
    weight: u16,
    style: FontStyle,
    offline: bool,
) -> Result<(PathBuf, bool)> {
    let cache_dir = font_cache_dir();
    let slug = slugify_family(family);
    let target = cache_dir.join(cache_filename(&slug, weight, style));

    if target.exists() {
        return Ok((target, false));
    }

    if offline || is_offline_env() {
        bail!(
            "Offline mode enabled and font '{family}' ({weight}, {}) is not in local cache",
            style.as_svg_attr()
        );
    }

    fs::create_dir_all(&cache_dir)
        .with_context(|| format!("Failed to create font cache dir {}", cache_dir.display()))?;

    let css_url = build_google_fonts_css_url(family, weight, style);

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("Mozilla/5.0 (compatible; bannergen/0.1)")
        .build()
        .new_agent();

    let css = agent
        .get(&css_url)
        .call()
        .with_context(|| {
            format!(
                "Failed to fetch Google Fonts CSS for '{family}' ({weight}, {})",
                style.as_svg_attr()
            )
        })?
        .body_mut()
        .read_to_string()
        .context("Failed to read Google Fonts CSS response")?;

    let font_url = extract_ttf_url_from_css(&css).with_context(|| {
        format!(
            "Google Fonts CSS for '{family}' (weight {weight}, {}) did not contain a TTF/OTF URL",
            style.as_svg_attr()
        )
    })?;

    let bytes = agent
        .get(&font_url)
        .call()
        .with_context(|| format!("Failed to download font file from {font_url}"))?
        .body_mut()
        .with_config()
        .limit(20 * 1024 * 1024)
        .read_to_vec()
        .context("Failed to read font binary payload")?;

    if !is_valid_sfnt(&bytes) {
        bail!("Downloaded payload from {font_url} is not a valid TTF/OTF font");
    }

    let tmp_suffix = match style {
        FontStyle::Normal => format!("{slug}-{weight}.tmp"),
        FontStyle::Italic => format!("{slug}-{weight}-italic.tmp"),
    };
    let tmp_path = cache_dir.join(tmp_suffix);
    fs::write(&tmp_path, &bytes)
        .with_context(|| format!("Failed to write temp font file {}", tmp_path.display()))?;
    fs::rename(&tmp_path, &target)
        .with_context(|| format!("Failed to move cached font into {}", target.display()))?;

    Ok((target, true))
}

fn default_weight_for_role(role: &str) -> u16 {
    match role {
        "display" | "heading" => 700,
        _ => 400,
    }
}

pub fn resolve_brand_fonts(brand: &LoadedBrand, offline: bool) -> (Vec<PathBuf>, Vec<String>) {
    let mut files = Vec::new();
    let mut warnings = Vec::new();

    for (role, spec) in brand.typography_roles() {
        let Some(spec) = spec else { continue };
        let weight = spec
            .weight
            .unwrap_or_else(|| default_weight_for_role(role));

        if let Some(file) = &spec.file {
            let resolved = brand.resolve_path(file);
            if resolved.exists() {
                files.push(resolved);
            } else {
                warnings.push(format!(
                    "Font file for '{role}' not found: {}",
                    resolved.display()
                ));
            }
            continue;
        }

        if spec.google {
            match fetch_google_font_to_cache(&spec.family, weight, spec.style, offline) {
                Ok((cached_path, _downloaded)) => files.push(cached_path),
                Err(err) => warnings.push(format!(
                    "Failed to resolve Google Font '{}' ({weight}, {}) for '{role}': {err}",
                    spec.family,
                    spec.style.as_svg_attr()
                )),
            }
        }
    }

    (files, warnings)
}

pub fn sync_brand_fonts(brand: &LoadedBrand, offline: bool) -> FontSyncReport {
    let cache_dir = font_cache_dir();
    let mut synced = Vec::new();
    let mut warnings = Vec::new();

    for (role, spec) in brand.typography_roles() {
        let Some(spec) = spec else { continue };
        let weight = spec
            .weight
            .unwrap_or_else(|| default_weight_for_role(role));

        if let Some(file) = &spec.file {
            let resolved = brand.resolve_path(file);
            if resolved.exists() {
                synced.push(FontSyncEntry {
                    family: spec.family.clone(),
                    weight,
                    style: spec.style,
                    path: resolved,
                    source: "local".into(),
                });
            } else {
                warnings.push(format!(
                    "Local font file for '{role}' not found: {}",
                    resolved.display()
                ));
            }
            continue;
        }

        if spec.google {
            match fetch_google_font_to_cache(&spec.family, weight, spec.style, offline) {
                Ok((path, downloaded)) => synced.push(FontSyncEntry {
                    family: spec.family.clone(),
                    weight,
                    style: spec.style,
                    path,
                    source: if downloaded {
                        "google-downloaded".into()
                    } else {
                        "google-cached".into()
                    },
                }),
                Err(err) => warnings.push(format!(
                    "Could not sync Google Font '{}' ({weight}, {}) for '{role}': {err}",
                    spec.family,
                    spec.style.as_svg_attr()
                )),
            }
        }
    }

    FontSyncReport {
        cache_dir,
        synced,
        warnings,
    }
}

pub fn clear_font_cache() -> Result<PathBuf> {
    let dir = font_cache_dir();
    if dir.exists() {
        fs::remove_dir_all(&dir)
            .with_context(|| format!("Failed to clear font cache {}", dir.display()))?;
    }
    Ok(dir)
}

pub fn build_usvg_fontdb(extra_font_files: &[PathBuf]) -> resvg::usvg::fontdb::Database {
    let mut db = resvg::usvg::fontdb::Database::new();
    db.load_font_data(NOTO_SANS_REGULAR.to_vec());
    db.load_font_data(NOTO_SANS_BOLD.to_vec());
    db.load_font_data(FIRA_CODE_REGULAR.to_vec());

    for path in extra_font_files {
        if Path::new(path).exists() {
            let _ = db.load_font_file(path);
        }
    }

    db.load_system_fonts();
    db.set_sans_serif_family("Noto Sans");
    db.set_monospace_family("Fira Code");
    db
}

pub fn build_cosmic_font_system(extra_font_files: &[PathBuf]) -> cosmic_text::FontSystem {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(NOTO_SANS_REGULAR.to_vec());
    db.load_font_data(NOTO_SANS_BOLD.to_vec());
    db.load_font_data(FIRA_CODE_REGULAR.to_vec());

    for path in extra_font_files {
        if Path::new(path).exists() {
            let _ = db.load_font_file(path);
        }
    }

    db.load_system_fonts();
    db.set_sans_serif_family("Noto Sans");
    db.set_monospace_family("Fira Code");
    cosmic_text::FontSystem::new_with_locale_and_db("en-US".to_string(), db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_ttf_url_from_google_css() {
        let css = r#"
        @font-face {
          font-family: 'Plus Jakarta Sans';
          font-style: normal;
          font-weight: 700;
          src: url(https://fonts.gstatic.com/s/plusjakartasans/v8/LDIbaomQNQcsA88c7O9yZ4KMCoOg4IA6-91aHEjcWuA_TknNSg.ttf) format('truetype');
        }
        "#;
        let url = extract_ttf_url_from_css(css).unwrap();
        assert!(url.ends_with(".ttf"));
        assert!(url.contains("fonts.gstatic.com"));
    }

    #[test]
    fn builds_normal_and_italic_google_fonts_urls() {
        assert_eq!(
            build_google_fonts_css_url("Space Grotesk", 700, FontStyle::Normal),
            "https://fonts.googleapis.com/css2?family=Space+Grotesk:wght@700&display=swap"
        );
        assert_eq!(
            build_google_fonts_css_url("Playfair Display", 600, FontStyle::Italic),
            "https://fonts.googleapis.com/css2?family=Playfair+Display:ital,wght@1,600&display=swap"
        );
    }
}
