pub mod inspect;
pub mod sheet;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use image::{ImageFormat, RgbImage, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::brand::LoadedBrand;
use crate::fonts::build_usvg_fontdb;
use crate::presets::Preset;
use crate::render::inspect::check_geometry;
use crate::svg::compiler::{RenderData, RenderWarning, compile_svg};
use crate::templates::LoadedTemplate;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Png,
    Svg,
    Webp,
    Jpg,
}

impl OutputFormat {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "svg" => Ok(Self::Svg),
            "webp" => Ok(Self::Webp),
            "jpg" | "jpeg" => Ok(Self::Jpg),
            other => bail!("Unsupported output format '{other}' (expected: png, svg, webp, jpg)"),
        }
    }

    pub fn ext(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Webp => "webp",
            Self::Jpg => "jpg",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenderReport {
    pub preset: String,
    pub template: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    pub width: u32,
    pub height: u32,
    pub guides: bool,
    pub outputs: Vec<PathBuf>,
    pub warnings: Vec<RenderWarning>,
}

fn unpremultiply_rgba(pixmap: &Pixmap) -> RgbaImage {
    let mut raw = Vec::with_capacity((pixmap.width() * pixmap.height() * 4) as usize);
    for px in pixmap.pixels() {
        let a = px.alpha();
        if a == 0 {
            raw.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            raw.extend_from_slice(&[px.red(), px.green(), px.blue(), 255]);
        } else {
            let af = f32::from(a) / 255.0;
            let r = (f32::from(px.red()) / af).round().clamp(0.0, 255.0) as u8;
            let g = (f32::from(px.green()) / af).round().clamp(0.0, 255.0) as u8;
            let b = (f32::from(px.blue()) / af).round().clamp(0.0, 255.0) as u8;
            raw.extend_from_slice(&[r, g, b, a]);
        }
    }
    RgbaImage::from_raw(pixmap.width(), pixmap.height(), raw).expect("pixmap dimensions match")
}

fn rgba_to_rgb(rgba: &RgbaImage) -> RgbImage {
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, px) in rgba.enumerate_pixels() {
        rgb.put_pixel(x, y, image::Rgb([px[0], px[1], px[2]]));
    }
    rgb
}

pub fn render_banner(
    brand: &LoadedBrand,
    template: &LoadedTemplate,
    preset: &Preset,
    data: &RenderData,
    formats: &[OutputFormat],
    out_dir: &Path,
    file_stem: Option<&str>,
) -> Result<RenderReport> {
    let (report, _) = render_banner_with_preview(
        brand, template, preset, data, formats, out_dir, file_stem, false,
    )?;
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
pub fn render_banner_with_preview(
    brand: &LoadedBrand,
    template: &LoadedTemplate,
    preset: &Preset,
    data: &RenderData,
    formats: &[OutputFormat],
    out_dir: &Path,
    file_stem: Option<&str>,
    capture_png_preview: bool,
) -> Result<(RenderReport, Option<Vec<u8>>)> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("Failed to create output directory: {}", out_dir.display()))?;

    let compiled = compile_svg(brand, template, preset, data)?;
    let fontdb = build_usvg_fontdb(&compiled.resolved_font_files);
    let options = Options {
        fontdb: Arc::new(fontdb),
        ..Options::default()
    };

    let tree = Tree::from_str(&compiled.svg, &options)
        .context("Failed to parse compiled SVG into usvg tree")?;

    let mut warnings = compiled.warnings;
    warnings.extend(check_geometry(&tree, preset, &compiled.tracked_slots));

    let needs_raster = capture_png_preview || formats.iter().any(|f| *f != OutputFormat::Svg);
    let pixmap = if needs_raster {
        let mut pm = Pixmap::new(preset.width, preset.height)
            .context("Failed to allocate target pixel buffer")?;
        resvg::render(&tree, Transform::default(), &mut pm.as_mut());
        Some(pm)
    } else {
        None
    };

    let mut default_stem = preset.id.clone();
    if let Some(theme) = &brand.active_theme {
        default_stem.push('-');
        default_stem.push_str(theme);
    }
    if data.guides {
        default_stem.push_str("-guides");
    }
    let stem = file_stem.unwrap_or(&default_stem);

    let mut outputs = Vec::with_capacity(formats.len());
    for fmt in formats {
        let out_path = out_dir.join(format!("{stem}.{}", fmt.ext()));
        match fmt {
            OutputFormat::Svg => {
                fs::write(&out_path, &compiled.svg)
                    .with_context(|| format!("Failed to write SVG to {}", out_path.display()))?;
            }
            OutputFormat::Png => {
                let pm = pixmap.as_ref().expect("raster pixmap allocated");
                pm.save_png(&out_path)
                    .with_context(|| format!("Failed to write PNG to {}", out_path.display()))?;
            }
            OutputFormat::Webp => {
                let pm = pixmap.as_ref().expect("raster pixmap allocated");
                let rgba = unpremultiply_rgba(pm);
                rgba.save_with_format(&out_path, ImageFormat::WebP)
                    .with_context(|| format!("Failed to write WebP to {}", out_path.display()))?;
            }
            OutputFormat::Jpg => {
                let pm = pixmap.as_ref().expect("raster pixmap allocated");
                let rgba = unpremultiply_rgba(pm);
                let rgb = rgba_to_rgb(&rgba);
                rgb.save_with_format(&out_path, ImageFormat::Jpeg)
                    .with_context(|| format!("Failed to write JPG to {}", out_path.display()))?;
            }
        }
        outputs.push(out_path);
    }

    let preview_png = if capture_png_preview {
        let pm = pixmap.as_ref().expect("raster pixmap allocated");
        Some(pm.encode_png().context("Failed to encode preview PNG")?)
    } else {
        None
    };

    Ok((
        RenderReport {
            preset: preset.id.clone(),
            template: template.manifest.id.clone(),
            theme: brand.active_theme.clone(),
            width: preset.width,
            height: preset.height,
            guides: data.guides,
            outputs,
            warnings,
        },
        preview_png,
    ))
}
