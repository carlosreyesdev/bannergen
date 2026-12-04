pub mod inspect;
pub mod sheet;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use anyhow::{Context, Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageFormat, RgbImage, RgbaImage};
use rayon::prelude::*;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::brand::LoadedBrand;
use crate::fonts::build_usvg_fontdb;
use crate::presets::Preset;
use crate::render::inspect::check_geometry;
use crate::render::sheet::ContactSheetItem;
use crate::svg::compiler::{RenderData, RenderWarning, compile_svg};
use crate::templates::LoadedTemplate;

pub const DEFAULT_DPI: f32 = 96.0;
const MAX_INTERNAL_RASTER_DIM: u32 = 6144;
const MAX_INTERNAL_RASTER_PIXELS: u64 = 36_000_000;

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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderOptions {
    /// Output pixel scale multiplier (1.0 = preset 1x, 2.0 = @2x HiDPI/Retina).
    pub scale: f32,
    /// Supersampling anti-aliasing factor (1 = off, 2..=4 = SSAA with linear-space Lanczos downscale).
    /// `None` uses smart auto: 2x when `scale < 2.0` and target fits within safety limits, else 1x.
    pub supersample: Option<u32>,
    /// Apply subtle anti-banding dithering on smooth gradients (never modifies flat solid colors).
    pub dither: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            supersample: None,
            dither: true,
        }
    }
}

impl RenderOptions {
    pub fn validated(self) -> Result<Self> {
        if !self.scale.is_finite() || !(0.25..=4.0).contains(&self.scale) {
            bail!(
                "Invalid --scale '{}': expected a number between 0.25 and 4.0",
                self.scale
            );
        }
        if let Some(ss) = self.supersample
            && !(1..=4).contains(&ss)
        {
            bail!(
                "Invalid --supersample '{}': expected an integer between 1 and 4",
                ss
            );
        }
        Ok(self)
    }

    pub fn effective_supersample(&self, out_w: u32, out_h: u32) -> u32 {
        let requested = match self.supersample {
            Some(s) => s.clamp(1, 4),
            None => {
                if self.scale < 1.99 && out_w.max(out_h) <= 2560 {
                    2
                } else {
                    1
                }
            }
        };

        let mut ss = requested;
        while ss > 1 {
            let sw = out_w.saturating_mul(ss);
            let sh = out_h.saturating_mul(ss);
            let pixels = u64::from(sw).saturating_mul(u64::from(sh));
            if sw <= MAX_INTERNAL_RASTER_DIM
                && sh <= MAX_INTERNAL_RASTER_DIM
                && pixels <= MAX_INTERNAL_RASTER_PIXELS
            {
                break;
            }
            ss -= 1;
        }
        ss.max(1)
    }
}

fn default_report_scale() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenderReport {
    pub preset: String,
    pub template: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_report_scale")]
    pub scale: f32,
    pub guides: bool,
    pub outputs: Vec<PathBuf>,
    pub warnings: Vec<RenderWarning>,
}

fn srgb_to_linear_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut lut = [0.0f32; 256];
        for (i, slot) in lut.iter_mut().enumerate() {
            let s = i as f32 / 255.0;
            *slot = if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            };
        }
        lut
    })
}

#[inline]
fn linear_to_srgb_f32(lin: f32) -> f32 {
    let c = lin.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    s * 255.0
}

const BAYER_4X4: [[f32; 4]; 4] = [
    [0.0 / 16.0, 8.0 / 16.0, 2.0 / 16.0, 10.0 / 16.0],
    [12.0 / 16.0, 4.0 / 16.0, 14.0 / 16.0, 6.0 / 16.0],
    [3.0 / 16.0, 11.0 / 16.0, 1.0 / 16.0, 9.0 / 16.0],
    [15.0 / 16.0, 7.0 / 16.0, 13.0 / 16.0, 5.0 / 16.0],
];

#[inline]
fn bayer_offset(x: usize, y: usize) -> f32 {
    // Centered in [-0.46875, +0.46875]
    BAYER_4X4[y & 3][x & 3] - (7.5 / 16.0)
}

#[inline]
fn mitchell_weight(x: f32) -> f32 {
    let ax = x.abs();
    const B: f32 = 1.0 / 3.0;
    const C: f32 = 1.0 / 3.0;
    if ax < 1.0 {
        ((12.0 - 9.0 * B - 6.0 * C) * ax * ax * ax
            + (-18.0 + 12.0 * B + 6.0 * C) * ax * ax
            + (6.0 - 2.0 * B))
            / 6.0
    } else if ax < 2.0 {
        ((-B - 6.0 * C) * ax * ax * ax
            + (6.0 * B + 30.0 * C) * ax * ax
            + (-12.0 * B - 48.0 * C) * ax
            + (8.0 * B + 24.0 * C))
            / 6.0
    } else {
        0.0
    }
}

struct AxisTap {
    start: usize,
    weights: Vec<f32>,
}

fn build_mitchell_taps(src_len: usize, dst_len: usize) -> Vec<AxisTap> {
    let ratio = src_len as f32 / dst_len as f32;
    let scale = ratio.max(1.0);
    let support = 2.0 * scale;
    let mut taps = Vec::with_capacity(dst_len);

    for dst in 0..dst_len {
        let center = (dst as f32 + 0.5) * ratio - 0.5;
        let left = (center - support).floor().max(0.0) as usize;
        let right = (center + support).ceil().min((src_len - 1) as f32) as usize;

        let mut weights = Vec::with_capacity(right - left + 1);
        let mut sum = 0.0f32;
        for src in left..=right {
            let w = mitchell_weight((src as f32 - center) / scale);
            weights.push(w);
            sum += w;
        }
        if sum.abs() > 1e-6 {
            let inv = 1.0 / sum;
            for w in &mut weights {
                *w *= inv;
            }
        }
        taps.push(AxisTap {
            start: left,
            weights,
        });
    }

    taps
}

/// Downsample a `tiny_skia::Pixmap` (premultiplied sRGB RGBA) to `(dst_w, dst_h)` in
/// gamma-correct linear light using a separable Mitchell-Netravali (B=1/3, C=1/3) filter,
/// producing crisp, halo-free text and vector edges with optional sub-LSB ordered dithering.
pub(crate) fn downsample_pixmap_linear(
    pixmap: &Pixmap,
    dst_w: u32,
    dst_h: u32,
    dither: bool,
) -> RgbaImage {
    let src_w = pixmap.width() as usize;
    let src_h = pixmap.height() as usize;
    let dw = dst_w as usize;
    let dh = dst_h as usize;

    let lut = srgb_to_linear_lut();

    // 1. Convert premultiplied sRGB -> premultiplied linear f32 RGBA (parallel across rows)
    let pixels = pixmap.pixels();
    let mut src_lin = vec![0.0f32; src_w * src_h * 4];
    src_lin
        .par_chunks_mut(src_w * 4)
        .enumerate()
        .for_each(|(y, row_out)| {
            let row_px = &pixels[y * src_w..(y + 1) * src_w];
            for (x, px) in row_px.iter().enumerate() {
                let a = px.alpha();
                if a == 0 {
                    continue;
                }
                let base = x * 4;
                if a == 255 {
                    row_out[base] = lut[px.red() as usize];
                    row_out[base + 1] = lut[px.green() as usize];
                    row_out[base + 2] = lut[px.blue() as usize];
                    row_out[base + 3] = 1.0;
                } else {
                    let af = f32::from(a) / 255.0;
                    let inv_a = 1.0 / af;
                    let sr = (f32::from(px.red()) * inv_a).round().clamp(0.0, 255.0) as usize;
                    let sg = (f32::from(px.green()) * inv_a).round().clamp(0.0, 255.0) as usize;
                    let sb = (f32::from(px.blue()) * inv_a).round().clamp(0.0, 255.0) as usize;
                    row_out[base] = lut[sr] * af;
                    row_out[base + 1] = lut[sg] * af;
                    row_out[base + 2] = lut[sb] * af;
                    row_out[base + 3] = af;
                }
            }
        });

    // Mitchell-Netravali (B=1/3, C=1/3) gives sharp, ringing-free downscaling for vector text
    let x_taps = build_mitchell_taps(src_w, dw);
    let y_taps = build_mitchell_taps(src_h, dh);

    // 2. Horizontal pass: src_w x src_h -> dw x src_h
    let mut temp = vec![0.0f32; dw * src_h * 4];
    temp.par_chunks_mut(dw * 4)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let src_row = &src_lin[y * src_w * 4..(y + 1) * src_w * 4];
            for (x, tap) in x_taps.iter().enumerate() {
                let mut acc = [0.0f32; 4];
                for (k, &w) in tap.weights.iter().enumerate() {
                    let si = (tap.start + k) * 4;
                    acc[0] += src_row[si] * w;
                    acc[1] += src_row[si + 1] * w;
                    acc[2] += src_row[si + 2] * w;
                    acc[3] += src_row[si + 3] * w;
                }
                let di = x * 4;
                dst_row[di] = acc[0];
                dst_row[di + 1] = acc[1];
                dst_row[di + 2] = acc[2];
                dst_row[di + 3] = acc[3];
            }
        });

    // 3. Vertical pass: dw x src_h -> dw x dh, linear premul -> straight sRGB u8
    let mut out = vec![0u8; dw * dh * 4];
    out.par_chunks_mut(dw * 4)
        .enumerate()
        .for_each(|(y, out_row)| {
            let tap = &y_taps[y];
            for x in 0..dw {
                let mut acc = [0.0f32; 4];
                for (k, &w) in tap.weights.iter().enumerate() {
                    let si = ((tap.start + k) * dw + x) * 4;
                    acc[0] += temp[si] * w;
                    acc[1] += temp[si + 1] * w;
                    acc[2] += temp[si + 2] * w;
                    acc[3] += temp[si + 3] * w;
                }

                let a = acc[3].clamp(0.0, 1.0);
                let oi = x * 4;
                if a <= 1e-5 {
                    out_row[oi..oi + 4].copy_from_slice(&[0, 0, 0, 0]);
                    continue;
                }

                let inv_a = 1.0 / a;
                let sr = linear_to_srgb_f32(acc[0] * inv_a);
                let sg = linear_to_srgb_f32(acc[1] * inv_a);
                let sb = linear_to_srgb_f32(acc[2] * inv_a);
                let sa = (a * 255.0).round().clamp(0.0, 255.0) as u8;

                if dither {
                    let d = bayer_offset(x, y);
                    let quant = |v: f32| -> u8 {
                        // Only dither fractional (non-flat) values so solid colors remain bit-exact
                        let adj = if (v - v.round()).abs() > 1e-3 {
                            v + d
                        } else {
                            v
                        };
                        adj.round().clamp(0.0, 255.0) as u8
                    };
                    out_row[oi] = quant(sr);
                    out_row[oi + 1] = quant(sg);
                    out_row[oi + 2] = quant(sb);
                    out_row[oi + 3] = sa;
                } else {
                    out_row[oi] = sr.round().clamp(0.0, 255.0) as u8;
                    out_row[oi + 1] = sg.round().clamp(0.0, 255.0) as u8;
                    out_row[oi + 2] = sb.round().clamp(0.0, 255.0) as u8;
                    out_row[oi + 3] = sa;
                }
            }
        });

    RgbaImage::from_raw(dst_w, dst_h, out).expect("output dimensions match")
}

/// Apply subtle ordered dithering strictly on monotonic shallow 8-bit gradient transitions
/// (neighbor channel delta 1..=4, max neighbor delta < 12, monotonic along X or Y) so dark
/// SVG gradients rasterized by `tiny-skia` lose staircase banding while flat solids, procedural
/// grain, and crisp vector edges/typography stay untouched.
pub(crate) fn apply_gradient_anti_banding_dither(img: &mut RgbaImage) {
    let w = img.width() as usize;
    let h = img.height() as usize;
    if w < 3 || h < 3 {
        return;
    }

    let src = img.as_raw().clone();
    let dst = img.as_mut();

    for y in 1..(h - 1) {
        let row = y * w;
        for x in 1..(w - 1) {
            let idx = (row + x) * 4;
            if src[idx + 3] != 255 {
                continue;
            }

            let li = (row + x - 1) * 4;
            let ri = (row + x + 1) * 4;
            let ui = ((y - 1) * w + x) * 4;
            let di = ((y + 1) * w + x) * 4;
            if src[li + 3] != 255 || src[ri + 3] != 255 || src[ui + 3] != 255 || src[di + 3] != 255
            {
                continue;
            }

            let mut max_diff = 0i32;
            let mut monotonic_gradient = false;
            for c in 0..3 {
                let cv = i32::from(src[idx + c]);
                let lv = i32::from(src[li + c]);
                let rv = i32::from(src[ri + c]);
                let uv = i32::from(src[ui + c]);
                let dv = i32::from(src[di + c]);

                let local_max = (lv - cv)
                    .abs()
                    .max((rv - cv).abs())
                    .max((uv - cv).abs())
                    .max((dv - cv).abs());
                if local_max > max_diff {
                    max_diff = local_max;
                }

                let h_mono = ((lv <= cv && cv <= rv) || (lv >= cv && cv >= rv))
                    && (1..=4).contains(&(rv - lv).abs());
                let v_mono = ((uv <= cv && cv <= dv) || (uv >= cv && cv >= dv))
                    && (1..=4).contains(&(dv - uv).abs());
                if h_mono || v_mono {
                    monotonic_gradient = true;
                }
            }

            // Only touch gentle monotonic gradient steps (skips solids, noise peaks, and hard edges)
            if monotonic_gradient && max_diff < 12 {
                let d = bayer_offset(x, y);
                for c in 0..3 {
                    let avg = (f32::from(src[idx + c]) * 4.0
                        + f32::from(src[li + c])
                        + f32::from(src[ri + c])
                        + f32::from(src[ui + c])
                        + f32::from(src[di + c]))
                        * 0.125;
                    dst[idx + c] = (avg + d).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

pub(crate) fn unpremultiply_rgba(pixmap: &Pixmap) -> RgbaImage {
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

pub(crate) fn rgba_to_rgb(rgba: &RgbaImage) -> RgbImage {
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, px) in rgba.enumerate_pixels() {
        rgb.put_pixel(x, y, image::Rgb([px[0], px[1], px[2]]));
    }
    rgb
}

/// Rasterize an SVG `Tree` using HiDPI `scale`, optional linear-space SSAA supersampling,
/// and optional gradient anti-banding dithering.
pub(crate) fn rasterize_tree(
    tree: &Tree,
    logical_w: u32,
    logical_h: u32,
    opts: RenderOptions,
) -> Result<RgbaImage> {
    let opts = opts.validated()?;
    let out_w = ((logical_w as f32) * opts.scale).round().max(1.0) as u32;
    let out_h = ((logical_h as f32) * opts.scale).round().max(1.0) as u32;
    let ssaa = opts.effective_supersample(out_w, out_h);

    let work_w = out_w.saturating_mul(ssaa);
    let work_h = out_h.saturating_mul(ssaa);
    let work_scale = opts.scale * (ssaa as f32);

    let mut pm = Pixmap::new(work_w, work_h).context("Failed to allocate target pixel buffer")?;
    resvg::render(
        tree,
        Transform::from_scale(work_scale, work_scale),
        &mut pm.as_mut(),
    );

    if ssaa > 1 {
        Ok(downsample_pixmap_linear(&pm, out_w, out_h, opts.dither))
    } else {
        let mut rgba = unpremultiply_rgba(&pm);
        if opts.dither {
            apply_gradient_anti_banding_dither(&mut rgba);
        }
        Ok(rgba)
    }
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Encode an `RgbaImage` as lossless PNG (stripping alpha to 24-bit RGB when fully opaque
/// for ~25–35% smaller files) with `Default` compression + `Adaptive` filtering, and inject
/// a standard `pHYs` DPI metadata chunk (96 DPI at 1x, 192 DPI at 2x, etc.) right after `IHDR`.
pub(crate) fn encode_png_with_dpi(rgba: &RgbaImage, dpi: f32) -> Result<Vec<u8>> {
    let mut encoded = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut encoded, CompressionType::Default, PngFilter::Adaptive);
    let is_opaque = rgba.pixels().all(|p| p[3] == 255);
    if is_opaque {
        let rgb = rgba_to_rgb(rgba);
        encoder
            .write_image(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                ExtendedColorType::Rgb8,
            )
            .context("Failed to encode opaque RGB PNG image")?;
    } else {
        encoder
            .write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                ExtendedColorType::Rgba8,
            )
            .context("Failed to encode RGBA PNG image")?;
    }

    // Standard PNG layout: 8-byte signature + 25-byte IHDR chunk (4 len + 4 type + 13 data + 4 crc)
    if encoded.len() < 33 || &encoded[0..8] != b"\x89PNG\r\n\x1a\n" || &encoded[12..16] != b"IHDR" {
        return Ok(encoded);
    }

    let ppm = ((dpi.max(1.0)) / 0.0254)
        .round()
        .clamp(1.0, u32::MAX as f32) as u32;
    let mut phys_body = [0u8; 13];
    phys_body[0..4].copy_from_slice(b"pHYs");
    phys_body[4..8].copy_from_slice(&ppm.to_be_bytes());
    phys_body[8..12].copy_from_slice(&ppm.to_be_bytes());
    phys_body[12] = 1; // unit = meters
    let crc = crc32_ieee(&phys_body);

    let mut out = Vec::with_capacity(encoded.len() + 21);
    out.extend_from_slice(&encoded[..33]);
    out.extend_from_slice(&9u32.to_be_bytes());
    out.extend_from_slice(&phys_body);
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&encoded[33..]);
    Ok(out)
}

pub(crate) fn encode_jpeg_high_quality(rgb: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode_image(rgb)
        .context("Failed to encode high-quality JPEG")?;
    Ok(out)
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
    let opts = RenderOptions {
        scale: data.scale,
        ..RenderOptions::default()
    };
    let (report, _) = render_banner_with_options(
        brand, template, preset, data, formats, out_dir, file_stem, opts, false,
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
    let opts = RenderOptions {
        scale: data.scale,
        ..RenderOptions::default()
    };
    let (report, item) = render_banner_with_options(
        brand,
        template,
        preset,
        data,
        formats,
        out_dir,
        file_stem,
        opts,
        capture_png_preview,
    )?;
    let png = item.and_then(|i| i.png_bytes);
    Ok((report, png))
}

#[allow(clippy::too_many_arguments)]
pub fn render_banner_with_options(
    brand: &LoadedBrand,
    template: &LoadedTemplate,
    preset: &Preset,
    data: &RenderData,
    formats: &[OutputFormat],
    out_dir: &Path,
    file_stem: Option<&str>,
    opts: RenderOptions,
    capture_sheet_item: bool,
) -> Result<(RenderReport, Option<ContactSheetItem>)> {
    let opts = opts.validated()?;
    fs::create_dir_all(out_dir)
        .with_context(|| format!("Failed to create output directory: {}", out_dir.display()))?;

    let mut compile_data = data.clone();
    compile_data.scale = opts.scale;

    let compiled = compile_svg(brand, template, preset, &compile_data)?;
    let fontdb = build_usvg_fontdb(&compiled.resolved_font_files);
    let options = Options {
        fontdb: Arc::new(fontdb),
        dpi: DEFAULT_DPI,
        ..Options::default()
    };

    let tree = Tree::from_str(&compiled.svg, &options)
        .context("Failed to parse compiled SVG into usvg tree")?;

    let mut warnings = compiled.warnings;
    warnings.extend(check_geometry(&tree, preset, &compiled.tracked_slots));

    let out_w = ((preset.width as f32) * opts.scale).round().max(1.0) as u32;
    let out_h = ((preset.height as f32) * opts.scale).round().max(1.0) as u32;

    let needs_raster = formats.iter().any(|f| *f != OutputFormat::Svg);
    let rgba = if needs_raster {
        Some(rasterize_tree(&tree, preset.width, preset.height, opts)?)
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

    let png_dpi = DEFAULT_DPI * opts.scale;
    let mut cached_png_bytes: Option<Vec<u8>> = None;
    let mut outputs = Vec::with_capacity(formats.len());

    for fmt in formats {
        let out_path = out_dir.join(format!("{stem}.{}", fmt.ext()));
        match fmt {
            OutputFormat::Svg => {
                fs::write(&out_path, &compiled.svg)
                    .with_context(|| format!("Failed to write SVG to {}", out_path.display()))?;
            }
            OutputFormat::Png => {
                let img = rgba.as_ref().expect("raster image allocated");
                let bytes = encode_png_with_dpi(img, png_dpi)?;
                fs::write(&out_path, &bytes)
                    .with_context(|| format!("Failed to write PNG to {}", out_path.display()))?;
                if capture_sheet_item {
                    cached_png_bytes = Some(bytes);
                }
            }
            OutputFormat::Webp => {
                let img = rgba.as_ref().expect("raster image allocated");
                img.save_with_format(&out_path, ImageFormat::WebP)
                    .with_context(|| format!("Failed to write WebP to {}", out_path.display()))?;
            }
            OutputFormat::Jpg => {
                let img = rgba.as_ref().expect("raster image allocated");
                let rgb = rgba_to_rgb(img);
                let bytes = encode_jpeg_high_quality(&rgb, 95)?;
                fs::write(&out_path, &bytes)
                    .with_context(|| format!("Failed to write JPG to {}", out_path.display()))?;
            }
        }
        outputs.push(out_path);
    }

    let report = RenderReport {
        preset: preset.id.clone(),
        template: template.manifest.id.clone(),
        theme: brand.active_theme.clone(),
        width: out_w,
        height: out_h,
        scale: opts.scale,
        guides: data.guides,
        outputs,
        warnings,
    };

    let sheet_item = if capture_sheet_item {
        let png_bytes = match cached_png_bytes {
            Some(bytes) => Some(bytes),
            None => {
                if let Some(img) = rgba.as_ref() {
                    Some(encode_png_with_dpi(img, png_dpi)?)
                } else {
                    None
                }
            }
        };
        Some(ContactSheetItem {
            report: report.clone(),
            logical_width: preset.width,
            logical_height: preset.height,
            compiled_svg: Some(compiled.svg),
            resolved_font_files: compiled.resolved_font_files,
            png_bytes,
        })
    } else {
        None
    };

    Ok((report, sheet_item))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_encoder_embeds_valid_phys_dpi_chunk() {
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]));
        let bytes = encode_png_with_dpi(&img, 192.0).unwrap();

        // pHYs chunk starts immediately after 8-byte signature + 25-byte IHDR
        assert_eq!(&bytes[33..37], &9u32.to_be_bytes());
        assert_eq!(&bytes[37..41], b"pHYs");
        let ppm_x = u32::from_be_bytes(bytes[41..45].try_into().unwrap());
        let ppm_y = u32::from_be_bytes(bytes[45..49].try_into().unwrap());
        let unit = bytes[49];
        assert_eq!(ppm_x, 7559); // 192 DPI / 0.0254 m/in
        assert_eq!(ppm_y, 7559);
        assert_eq!(unit, 1);

        // Decodable by standard PNG decoder
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.width(), 4);
        assert_eq!(decoded.height(), 4);
    }

    #[test]
    fn gradient_anti_banding_preserves_flat_solids_and_smooths_shallow_steps() {
        // 1. Flat solid region must remain bit-exact
        let mut solid = RgbaImage::from_pixel(16, 16, image::Rgba([30, 41, 59, 255]));
        apply_gradient_anti_banding_dither(&mut solid);
        assert!(solid.pixels().all(|p| *p == image::Rgba([30, 41, 59, 255])));

        // 2. Shallow 2-level step (10 -> 12) gets broken up smoothly
        let mut grad = RgbaImage::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                let v = if x < 8 { 10 } else { 12 };
                grad.put_pixel(x, y, image::Rgba([v, v, v, 255]));
            }
        }
        apply_gradient_anti_banding_dither(&mut grad);
        let mut mid_vals = std::collections::BTreeSet::new();
        for y in 1..15 {
            mid_vals.insert(grad.get_pixel(7, y)[0]);
            mid_vals.insert(grad.get_pixel(8, y)[0]);
        }
        assert!(
            mid_vals.contains(&11),
            "expected intermediate dithered level 11 at gradient boundary, got {:?}",
            mid_vals
        );
    }
}
