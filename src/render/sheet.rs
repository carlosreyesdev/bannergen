use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

use crate::fonts::build_usvg_fontdb;
use crate::render::RenderReport;

pub struct ContactSheetItem {
    pub report: RenderReport,
    pub png_bytes: Vec<u8>,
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
    if items.is_empty() {
        return Ok(());
    }

    let sheet_w: f32 = 1600.0;
    let pad_x: f32 = 48.0;
    let card_w: f32 = sheet_w - pad_x * 2.0;
    let img_pad: f32 = 24.0;
    let max_img_w: f32 = card_w - img_pad * 2.0;
    let max_img_h: f32 = 440.0;
    let card_gap: f32 = 28.0;
    let header_h: f32 = 96.0;

    let total_warnings: usize = items.iter().map(|i| i.report.warnings.len()).sum();

    struct CardLayout {
        y: f32,
        card_h: f32,
        img_x: f32,
        img_y: f32,
        img_w: f32,
        img_h: f32,
    }

    let mut cursor_y = header_h + 24.0;
    let mut layouts = Vec::with_capacity(items.len());

    for item in items {
        let rw = item.report.width as f32;
        let rh = item.report.height as f32;
        let scale = (max_img_w / rw).min(max_img_h / rh).min(1.4);
        let img_w = (rw * scale).round();
        let img_h = (rh * scale).round();
        let warn_lines = item.report.warnings.len().min(3) as f32;
        let warn_h = if warn_lines > 0.0 {
            14.0 + warn_lines * 20.0
        } else {
            0.0
        };
        let card_h = 54.0 + img_h + img_pad + warn_h;
        let img_x = pad_x + (card_w - img_w) * 0.5;
        let img_y = cursor_y + 54.0;

        layouts.push(CardLayout {
            y: cursor_y,
            card_h,
            img_x,
            img_y,
            img_w,
            img_h,
        });
        cursor_y += card_h + card_gap;
    }

    let sheet_h = (cursor_y + 24.0).ceil() as u32;
    let mut svg = String::with_capacity(items.len() * 2048 + 4096);

    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{sheet_h}" viewBox="0 0 {w} {sheet_h}">
  <rect x="0" y="0" width="{w}" height="{sheet_h}" fill="#090D16" />
  <rect x="0" y="0" width="{w}" height="{header_h}" fill="#0F172A" />
  <line x1="0" y1="{header_h}" x2="{w}" y2="{header_h}" stroke="#1E293B" stroke-width="2" />
  <text x="{pad_x}" y="44" font-family="Noto Sans" font-weight="700" font-size="26" fill="#F8FAFC">bannergen · {brand}</text>
  <text x="{pad_x}" y="72" font-family="Fira Code, Noto Sans" font-size="14" fill="#94A3B8">{count} profile cover{plural} · {mode}</text>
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
    let pill_x = sheet_w - pad_x - pill_w;
    svg.push_str(&format!(
        r##"  <rect x="{pill_x:.1}" y="30" width="{pill_w:.1}" height="34" rx="17" fill="{pill_bg}" stroke="{pill_stroke}" stroke-width="1.5" />
  <text x="{tx:.1}" y="52" text-anchor="middle" font-family="Fira Code, Noto Sans" font-weight="700" font-size="13" fill="{pill_fg}">{pill_text}</text>
"##,
        tx = pill_x + pill_w * 0.5,
    ));

    for (item, lay) in items.iter().zip(layouts.iter()) {
        let r = &item.report;
        let b64 = STANDARD.encode(&item.png_bytes);
        let theme_tag = r
            .theme
            .as_ref()
            .map(|t| format!(" · theme:{t}"))
            .unwrap_or_default();
        let meta = format!("{}x{} · {}{}", r.width, r.height, r.template, theme_tag);

        let (badge_bg, badge_fg, badge_txt) = if r.warnings.is_empty() {
            ("#064E3B", "#6EE7B7", "OK".to_string())
        } else {
            ("#78350F", "#FDE68A", format!("{} WARN", r.warnings.len()))
        };
        let badge_w: f32 = 86.0;
        let badge_x = pad_x + card_w - 20.0 - badge_w;

        svg.push_str(&format!(
            r##"  <rect x="{pad_x}" y="{y:.1}" width="{card_w}" height="{ch:.1}" rx="14" fill="#111827" stroke="#1F2937" stroke-width="1.5" />
  <text x="{lx:.1}" y="{ly:.1}" font-family="Noto Sans" font-weight="700" font-size="19" fill="#F8FAFC">{preset}</text>
  <text x="{mx:.1}" y="{ly:.1}" font-family="Fira Code, Noto Sans" font-size="13" fill="#94A3B8">{meta}</text>
  <rect x="{badge_x:.1}" y="{by:.1}" width="{badge_w}" height="24" rx="12" fill="{badge_bg}" />
  <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="Fira Code, Noto Sans" font-weight="700" font-size="12" fill="{badge_fg}">{badge_txt}</text>
  <rect x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" fill="#020617" stroke="#334155" stroke-width="1.5" />
  <image x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" href="data:image/png;base64,{b64}" preserveAspectRatio="xMidYMid meet" />
"##,
            y = lay.y,
            ch = lay.card_h,
            lx = pad_x + 24.0,
            ly = lay.y + 34.0,
            mx = pad_x + 250.0,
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

        for (wi, warn) in r.warnings.iter().take(3).enumerate() {
            let wy = lay.img_y + lay.img_h + 24.0 + (wi as f32 * 20.0);
            let msg = format!("[{}] {}", warn.code, warn.message);
            let truncated_msg = if msg.chars().count() > 140 {
                format!("{}…", msg.chars().take(139).collect::<String>())
            } else {
                msg
            };
            svg.push_str(&format!(
                r##"  <text x="{wx:.1}" y="{wy:.1}" font-family="Fira Code, Noto Sans" font-size="12" fill="#FBBF24">{text}</text>
"##,
                wx = pad_x + 24.0,
                text = xml_escape(&truncated_msg),
            ));
        }
    }

    svg.push_str("</svg>");

    let fontdb = build_usvg_fontdb(&[]);
    let options = Options {
        fontdb: Arc::new(fontdb),
        ..Options::default()
    };
    let tree = Tree::from_str(&svg, &options).context("Failed to parse contact sheet SVG")?;
    let mut pixmap = Pixmap::new(sheet_w as u32, sheet_h)
        .context("Failed to allocate contact sheet pixel buffer")?;
    resvg::render(&tree, Transform::default(), &mut pixmap.as_mut());
    pixmap.save_png(out_path).with_context(|| {
        format!(
            "Failed to write contact sheet PNG to {}",
            out_path.display()
        )
    })?;

    Ok(())
}
