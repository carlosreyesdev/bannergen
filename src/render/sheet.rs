use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};
use resvg::usvg::{Options, Tree};

use crate::fonts::build_usvg_fontdb;
use crate::render::{
    DEFAULT_DPI, RenderOptions, RenderReport, apply_gradient_anti_banding_dither,
    downsample_pixmap_linear, encode_jpeg_high_quality, encode_png_with_dpi, rgba_to_rgb,
    unpremultiply_rgba,
};

pub struct ContactSheetItem {
    pub report: RenderReport,
    /// Logical SVG canvas width (preset width, before `--scale`).
    pub logical_width: u32,
    /// Logical SVG canvas height (preset height, before `--scale`).
    pub logical_height: u32,
    /// Compiled vector SVG for direct sharp rasterization into the contact sheet card.
    pub compiled_svg: Option<String>,
    /// Resolved font files required by `compiled_svg`.
    pub resolved_font_files: Vec<PathBuf>,
    /// Optional fallback raster PNG bytes if `compiled_svg` is absent.
    pub png_bytes: Option<Vec<u8>>,
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn generate_contact_sheet(
    brand_name: &str,
    items: &[ContactSheetItem],
    guides: bool,
    out_path: &Path,
) -> Result<()> {
    generate_contact_sheet_with_options(
        brand_name,
        items,
        guides,
        out_path,
        RenderOptions::default(),
    )
}

pub fn generate_contact_sheet_with_options(
    brand_name: &str,
    items: &[ContactSheetItem],
    guides: bool,
    out_path: &Path,
    opts: RenderOptions,
) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }

    let opts = opts.validated()?;
    let sheet_w: f32 = 1600.0;
    let two_col = items.len() >= 4;
    let pad_x: f32 = if two_col { 36.0 } else { 48.0 };
    let col_gap: f32 = 24.0;
    let card_w: f32 = if two_col {
        ((sheet_w - pad_x * 2.0 - col_gap) * 0.5).floor()
    } else {
        sheet_w - pad_x * 2.0
    };
    let img_pad: f32 = if two_col { 16.0 } else { 24.0 };
    let card_header_h: f32 = if two_col { 62.0 } else { 54.0 };
    let max_img_w: f32 = card_w - img_pad * 2.0;
    let max_img_h: f32 = if two_col { 290.0 } else { 380.0 };
    let card_gap: f32 = if two_col { 22.0 } else { 28.0 };
    let header_h: f32 = 92.0;

    let total_warnings: usize = items.iter().map(|i| i.report.warnings.len()).sum();

    struct CardLayout {
        x: f32,
        y: f32,
        card_h: f32,
        img_x: f32,
        img_y: f32,
        img_w: f32,
        img_h: f32,
    }

    let mut cursor_y = header_h + 24.0;
    let mut layouts = Vec::with_capacity(items.len());

    if two_col {
        for chunk in items.chunks(2) {
            let mut row_h: f32 = 0.0;
            let mut row_dims = Vec::with_capacity(chunk.len());
            for item in chunk {
                let rw = item.logical_width.max(1) as f32;
                let rh = item.logical_height.max(1) as f32;
                let card_scale = (max_img_w / rw).min(max_img_h / rh).min(1.4);
                let img_w = (rw * card_scale).round().max(1.0);
                let img_h = (rh * card_scale).round().max(1.0);
                let warn_lines = item.report.warnings.len().min(3) as f32;
                let warn_h = if warn_lines > 0.0 {
                    12.0 + warn_lines * 18.0
                } else {
                    0.0
                };
                let card_h = card_header_h + img_h + img_pad + warn_h;
                row_h = row_h.max(card_h);
                row_dims.push((img_w, img_h));
            }

            for (col, (img_w, img_h)) in row_dims.into_iter().enumerate() {
                let card_x = pad_x + (col as f32) * (card_w + col_gap);
                let img_x = (card_x + (card_w - img_w) * 0.5).round();
                let img_y = (cursor_y + card_header_h).round();
                layouts.push(CardLayout {
                    x: card_x,
                    y: cursor_y,
                    card_h: row_h,
                    img_x,
                    img_y,
                    img_w,
                    img_h,
                });
            }
            cursor_y += row_h + card_gap;
        }
    } else {
        for item in items {
            let rw = item.logical_width.max(1) as f32;
            let rh = item.logical_height.max(1) as f32;
            let card_scale = (max_img_w / rw).min(max_img_h / rh).min(1.4);
            let img_w = (rw * card_scale).round().max(1.0);
            let img_h = (rh * card_scale).round().max(1.0);
            let warn_lines = item.report.warnings.len().min(3) as f32;
            let warn_h = if warn_lines > 0.0 {
                14.0 + warn_lines * 20.0
            } else {
                0.0
            };
            let card_h = card_header_h + img_h + img_pad + warn_h;
            let img_x = (pad_x + (card_w - img_w) * 0.5).round();
            let img_y = (cursor_y + card_header_h).round();

            layouts.push(CardLayout {
                x: pad_x,
                y: cursor_y,
                card_h,
                img_x,
                img_y,
                img_w,
                img_h,
            });
            cursor_y += card_h + card_gap;
        }
    }

    let sheet_h = (cursor_y + 20.0).ceil() as u32;
    let mut svg = String::with_capacity(items.len() * 2048 + 4096);

    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{sheet_h}" viewBox="0 0 {w} {sheet_h}">
  <rect x="0" y="0" width="{w}" height="{sheet_h}" fill="#090D16" />
  <rect x="0" y="0" width="{w}" height="{header_h}" fill="#0F172A" />
  <line x1="0" y1="{header_h}" x2="{w}" y2="{header_h}" stroke="#1E293B" stroke-width="2" />
  <text x="{pad_x}" y="42" font-family="Noto Sans" font-weight="700" font-size="25" fill="#F8FAFC">bannergen · {brand}</text>
  <text x="{pad_x}" y="69" font-family="Fira Code, Noto Sans" font-size="14" fill="#94A3B8">{count} profile cover{plural} · {mode}</text>
"##,
        w = sheet_w as u32,
        brand = xml_escape(brand_name),
        count = items.len(),
        plural = if items.len() == 1 { "" } else { "s" },
        mode = if guides { "QA GUIDES ENABLED" } else { "CLEAN EXPORT" },
    ));

    let (pill_bg, pill_stroke, pill_fg, pill_text) = if total_warnings == 0 {
        (
            "#064E3B",
            "#10B981",
            "#A7F3D0",
            "ALL CHECKS PASSED".to_string(),
        )
    } else {
        (
            "#78350F",
            "#F59E0B",
            "#FDE68A",
            format!(
                "{total_warnings} WARNING{}",
                if total_warnings == 1 { "" } else { "S" }
            ),
        )
    };
    let pill_w = (pill_text.len() as f32 * 9.5 + 32.0).max(160.0);
    let pill_x = (sheet_w - pad_x - pill_w).round();
    svg.push_str(&format!(
        r##"  <rect x="{pill_x:.1}" y="28" width="{pill_w:.1}" height="34" rx="17" fill="{pill_bg}" stroke="{pill_stroke}" stroke-width="1.5" />
  <text x="{tx:.1}" y="50" text-anchor="middle" font-family="Fira Code, Noto Sans" font-weight="700" font-size="13" fill="{pill_fg}">{pill_text}</text>
"##,
        tx = pill_x + pill_w * 0.5,
    ));

    for (item, lay) in items.iter().zip(layouts.iter()) {
        let r = &item.report;
        let theme_tag = r
            .theme
            .as_ref()
            .map(|t| format!(" · theme:{t}"))
            .unwrap_or_default();
        let scale_tag = if (r.scale - 1.0).abs() > 0.01 {
            format!(" (@{:.2}x)", r.scale)
                .replace(".00x", "x")
                .replace(".50x", ".5x")
        } else {
            String::new()
        };
        let meta = format!(
            "{}x{}{} · {}{}",
            r.width, r.height, scale_tag, r.template, theme_tag
        );

        let (badge_bg, badge_fg, badge_txt) = if r.warnings.is_empty() {
            ("#064E3B", "#6EE7B7", "OK".to_string())
        } else {
            ("#78350F", "#FDE68A", format!("{} WARN", r.warnings.len()))
        };
        let badge_w: f32 = 82.0;
        let badge_x = (lay.x + card_w - 18.0 - badge_w).round();

        if two_col {
            svg.push_str(&format!(
                r##"  <rect x="{cx:.1}" y="{y:.1}" width="{card_w:.1}" height="{ch:.1}" rx="12" fill="#111827" stroke="#1F2937" stroke-width="1.5" />
  <text x="{lx:.1}" y="{ly:.1}" font-family="Noto Sans" font-weight="700" font-size="17" fill="#F8FAFC">{preset}</text>
  <text x="{lx:.1}" y="{my:.1}" font-family="Fira Code, Noto Sans" font-size="12" fill="#94A3B8">{meta}</text>
  <rect x="{badge_x:.1}" y="{by:.1}" width="{badge_w}" height="22" rx="11" fill="{badge_bg}" />
  <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="Fira Code, Noto Sans" font-weight="700" font-size="11" fill="{badge_fg}">{badge_txt}</text>
  <rect x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" fill="#020617" stroke="#334155" stroke-width="1.5" />
"##,
                cx = lay.x,
                y = lay.y,
                ch = lay.card_h,
                lx = lay.x + 18.0,
                ly = lay.y + 27.0,
                my = lay.y + 47.0,
                preset = xml_escape(&r.preset),
                meta = xml_escape(&meta),
                by = lay.y + 13.0,
                btx = badge_x + badge_w * 0.5,
                bty = lay.y + 28.0,
                ix = lay.img_x,
                iy = lay.img_y,
                iw = lay.img_w,
                ih = lay.img_h,
            ));
        } else {
            svg.push_str(&format!(
                r##"  <rect x="{cx:.1}" y="{y:.1}" width="{card_w:.1}" height="{ch:.1}" rx="14" fill="#111827" stroke="#1F2937" stroke-width="1.5" />
  <text x="{lx:.1}" y="{ly:.1}" font-family="Noto Sans" font-weight="700" font-size="19" fill="#F8FAFC">{preset}</text>
  <text x="{mx:.1}" y="{ly:.1}" font-family="Fira Code, Noto Sans" font-size="13" fill="#94A3B8">{meta}</text>
  <rect x="{badge_x:.1}" y="{by:.1}" width="{badge_w}" height="24" rx="12" fill="{badge_bg}" />
  <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="Fira Code, Noto Sans" font-weight="700" font-size="12" fill="{badge_fg}">{badge_txt}</text>
  <rect x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" fill="#020617" stroke="#334155" stroke-width="1.5" />
"##,
                cx = lay.x,
                y = lay.y,
                ch = lay.card_h,
                lx = lay.x + 24.0,
                ly = lay.y + 34.0,
                mx = lay.x + 250.0,
                preset = xml_escape(&r.preset),
                meta = xml_escape(&meta),
                by = lay.y + 16.0,
                btx = badge_x + badge_w * 0.5,
                bty = lay.y + 32.0,
                ix = lay.img_x,
                iy = lay.img_y,
                iw = lay.img_w,
                ih = lay.img_h,
            ));
        }

        // Only embed raster <image> in chrome SVG if no vector SVG was provided
        if item.compiled_svg.is_none()
            && let Some(png_bytes) = &item.png_bytes
        {
            let b64 = STANDARD.encode(png_bytes);
            svg.push_str(&format!(
                r##"  <image x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" href="data:image/png;base64,{b64}" preserveAspectRatio="xMidYMid meet" />
"##,
                ix = lay.img_x,
                iy = lay.img_y,
                iw = lay.img_w,
                ih = lay.img_h,
            ));
        }

        let max_warn_chars = if two_col { 86 } else { 140 };
        let warn_step = if two_col { 18.0 } else { 20.0 };
        let warn_size = if two_col { 11 } else { 12 };
        for (wi, warn) in r.warnings.iter().take(3).enumerate() {
            let wy = lay.img_y + lay.img_h + 20.0 + (wi as f32 * warn_step);
            let msg = format!("[{}] {}", warn.code, warn.message);
            let truncated_msg = if msg.chars().count() > max_warn_chars {
                format!(
                    "{}…",
                    msg.chars().take(max_warn_chars - 1).collect::<String>()
                )
            } else {
                msg
            };
            svg.push_str(&format!(
                r##"  <text x="{wx:.1}" y="{wy:.1}" font-family="Fira Code, Noto Sans" font-size="{warn_size}" fill="#FBBF24">{text}</text>
"##,
                wx = lay.x + if two_col { 18.0 } else { 24.0 },
                text = xml_escape(&truncated_msg),
            ));
        }
    }

    svg.push_str("</svg>");

    let sheet_scale = opts.scale.clamp(0.25, 2.0);
    let out_w = (sheet_w * sheet_scale).round().max(1.0) as u32;
    let out_h = ((sheet_h as f32) * sheet_scale).round().max(1.0) as u32;
    let ssaa = opts.effective_supersample(out_w, out_h);

    let work_w = out_w.saturating_mul(ssaa);
    let work_h = out_h.saturating_mul(ssaa);
    let work_scale = sheet_scale * (ssaa as f32);

    let fontdb = build_usvg_fontdb(&[]);
    let usvg_opts = Options {
        fontdb: Arc::new(fontdb),
        dpi: DEFAULT_DPI,
        ..Options::default()
    };
    let tree = Tree::from_str(&svg, &usvg_opts).context("Failed to parse contact sheet SVG")?;
    let mut pixmap = Pixmap::new(work_w, work_h)
        .context("Failed to allocate contact sheet pixel buffer")?;
    resvg::render(
        &tree,
        Transform::from_scale(work_scale, work_scale),
        &mut pixmap.as_mut(),
    );

    // Directly rasterize each banner from its vector SVG into exact card pixel dimensions
    // (eliminates 1x PNG resampling/upscaling blur completely).
    for (item, lay) in items.iter().zip(layouts.iter()) {
        let Some(banner_svg) = &item.compiled_svg else {
            continue;
        };
        let card_px_x = (lay.img_x * work_scale).round() as i32;
        let card_px_y = (lay.img_y * work_scale).round() as i32;
        let card_px_w = (lay.img_w * work_scale).round().max(1.0) as u32;
        let card_px_h = (lay.img_h * work_scale).round().max(1.0) as u32;

        let item_fontdb = build_usvg_fontdb(&item.resolved_font_files);
        let item_opts = Options {
            fontdb: Arc::new(item_fontdb),
            dpi: DEFAULT_DPI,
            ..Options::default()
        };
        let banner_tree = Tree::from_str(banner_svg, &item_opts).with_context(|| {
            format!(
                "Failed to parse compiled SVG for contact sheet card '{}'",
                item.report.preset
            )
        })?;

        let sx = card_px_w as f32 / item.logical_width.max(1) as f32;
        let sy = card_px_h as f32 / item.logical_height.max(1) as f32;

        let mut card_pm = Pixmap::new(card_px_w, card_px_h)
            .context("Failed to allocate contact sheet card pixel buffer")?;
        resvg::render(
            &banner_tree,
            Transform::from_scale(sx, sy),
            &mut card_pm.as_mut(),
        );
        pixmap.draw_pixmap(
            card_px_x,
            card_px_y,
            card_pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    let rgba = if ssaa > 1 {
        downsample_pixmap_linear(&pixmap, out_w, out_h, opts.dither)
    } else {
        let mut img = unpremultiply_rgba(&pixmap);
        if opts.dither {
            apply_gradient_anti_banding_dither(&mut img);
        }
        img
    };

    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let bytes = match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = rgba_to_rgb(&rgba);
            encode_jpeg_high_quality(&rgb, 85)?
        }
        _ => encode_png_with_dpi(&rgba, DEFAULT_DPI * sheet_scale)?,
    };

    fs::write(out_path, bytes).with_context(|| {
        format!(
            "Failed to write contact sheet image to {}",
            out_path.display()
        )
    })?;

    Ok(())
}
