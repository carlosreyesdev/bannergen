use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use xmltree::{Element, XMLNode};

use crate::fonts::build_usvg_fontdb;

const SHAPE_GEOMETRY_ATTRS: &[&str] = &[
    "x",
    "y",
    "width",
    "height",
    "rx",
    "ry",
    "cx",
    "cy",
    "r",
    "d",
    "points",
    "x1",
    "y1",
    "x2",
    "y2",
    "transform",
];

/// Clone an SVG shape element preserving only its geometric & transform attributes
/// (suitable for `<clipPath>` children or pure noise overlays).
pub fn clone_shape_geometry(el: &Element) -> Element {
    let mut cloned = Element::new(&el.name);
    for attr in SHAPE_GEOMETRY_ATTRS {
        if let Some(val) = el.attributes.get(*attr) {
            cloned.attributes.insert((*attr).to_string(), val.clone());
        }
    }
    cloned
}

/// Build a deterministic monochrome procedural grain `<filter>` clipped strictly
/// to the target element's `SourceAlpha` (preserves rounded corners and paths).
pub fn build_noise_filter(id: &str, frequency: f32, seed: u32) -> Element {
    let freq = frequency.clamp(0.01, 4.0);

    let mut filter = Element::new("filter");
    filter.attributes.insert("id".into(), id.to_string());
    filter.attributes.insert("x".into(), "0%".into());
    filter.attributes.insert("y".into(), "0%".into());
    filter.attributes.insert("width".into(), "100%".into());
    filter.attributes.insert("height".into(), "100%".into());
    filter
        .attributes
        .insert("color-interpolation-filters".into(), "sRGB".into());

    let mut turb = Element::new("feTurbulence");
    turb.attributes.insert("type".into(), "fractalNoise".into());
    turb.attributes
        .insert("baseFrequency".into(), format!("{freq:.3}"));
    turb.attributes.insert("numOctaves".into(), "3".into());
    turb.attributes.insert("seed".into(), seed.to_string());
    turb.attributes
        .insert("stitchTiles".into(), "stitch".into());
    turb.attributes.insert("result".into(), "turb".into());

    let mut desat = Element::new("feColorMatrix");
    desat.attributes.insert("type".into(), "saturate".into());
    desat.attributes.insert("values".into(), "0".into());
    desat.attributes.insert("in".into(), "turb".into());
    desat.attributes.insert("result".into(), "gray".into());

    let mut comp = Element::new("feComposite");
    comp.attributes.insert("in".into(), "gray".into());
    comp.attributes.insert("in2".into(), "SourceAlpha".into());
    comp.attributes.insert("operator".into(), "in".into());

    filter.children.push(XMLNode::Element(turb));
    filter.children.push(XMLNode::Element(desat));
    filter.children.push(XMLNode::Element(comp));
    filter
}

/// Rasterize a background-only SVG once into a `Pixmap` of `(width * scale, height * scale)`.
pub fn render_svg_to_pixmap(
    svg: &str,
    width: u32,
    height: u32,
    scale: f32,
    resolved_font_files: &[PathBuf],
) -> Result<Pixmap> {
    let fontdb = build_usvg_fontdb(resolved_font_files);
    let options = Options {
        fontdb: Arc::new(fontdb),
        ..Options::default()
    };
    let tree = Tree::from_str(svg, &options)
        .context("Failed to parse background SVG for backdrop-blur pass")?;
    let eff_scale = scale.clamp(0.25, 4.0);
    let pw = ((width as f32) * eff_scale).round().max(1.0) as u32;
    let ph = ((height as f32) * eff_scale).round().max(1.0) as u32;
    let mut pixmap = Pixmap::new(pw, ph).context("Failed to allocate backdrop-blur pixmap")?;
    let transform = Transform::from_scale(eff_scale, eff_scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Produce a blurred (and optionally saturated) PNG data URI from a rendered background `Pixmap`.
pub fn encode_blurred_backdrop_data_uri(
    bg_pixmap: &Pixmap,
    sigma_px: f32,
    saturate: f32,
) -> Result<String> {
    let orig_w = bg_pixmap.width() as usize;
    let orig_h = bg_pixmap.height() as usize;

    let (mut buf, w, h, eff_sigma) = if (orig_w > 960 || orig_h > 960) && sigma_px >= 6.0 {
        let (down, dw, dh) = downsample_2x(bg_pixmap.data(), orig_w, orig_h);
        (down, dw, dh, sigma_px * 0.5)
    } else {
        (bg_pixmap.data().to_vec(), orig_w, orig_h, sigma_px)
    };

    if eff_sigma > 0.25 {
        gaussian_approx_box_blur_rgba(&mut buf, w, h, eff_sigma);
    }

    if (saturate - 1.0).abs() > 0.01 {
        apply_saturation_premultiplied_rgba(&mut buf, saturate.clamp(0.0, 3.0));
    }

    let mut out_pm =
        Pixmap::new(w as u32, h as u32).context("Failed to allocate blurred output pixmap")?;
    out_pm.data_mut().copy_from_slice(&buf);
    let png_bytes = out_pm
        .encode_png()
        .context("Failed to encode blurred backdrop PNG")?;
    let encoded = STANDARD.encode(png_bytes);
    Ok(format!("data:image/png;base64,{encoded}"))
}

fn downsample_2x(src: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let dw = w.div_ceil(2).max(1);
    let dh = h.div_ceil(2).max(1);
    let mut out = vec![0u8; dw * dh * 4];

    for dy in 0..dh {
        let sy0 = (dy * 2).min(h - 1);
        let sy1 = (dy * 2 + 1).min(h - 1);
        for dx in 0..dw {
            let sx0 = (dx * 2).min(w - 1);
            let sx1 = (dx * 2 + 1).min(w - 1);

            let i00 = (sy0 * w + sx0) * 4;
            let i10 = (sy0 * w + sx1) * 4;
            let i01 = (sy1 * w + sx0) * 4;
            let i11 = (sy1 * w + sx1) * 4;
            let di = (dy * dw + dx) * 4;

            for c in 0..4 {
                let sum = src[i00 + c] as u32
                    + src[i10 + c] as u32
                    + src[i01 + c] as u32
                    + src[i11 + c] as u32;
                out[di + c] = ((sum + 2) / 4) as u8;
            }
        }
    }

    (out, dw, dh)
}

fn boxes_for_gauss(sigma: f32) -> [usize; 3] {
    let n = 3.0_f32;
    let w_ideal = ((12.0 * sigma * sigma / n) + 1.0).sqrt();
    let mut wl = w_ideal.floor() as isize;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;

    let m_ideal = (12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n)
        / (-4.0 * wl as f32 - 4.0);
    let m = m_ideal.round().clamp(0.0, 3.0) as usize;

    let mut sizes = [1usize; 3];
    for (i, slot) in sizes.iter_mut().enumerate() {
        let d = if i < m { wl } else { wu };
        *slot = ((d - 1) / 2) as usize;
    }
    sizes
}

/// Fast O(W*H) 3-pass separable box blur approximating a Gaussian blur of standard deviation `sigma`.
pub fn gaussian_approx_box_blur_rgba(buf: &mut [u8], w: usize, h: usize, sigma: f32) {
    if w == 0 || h == 0 || buf.len() != w * h * 4 {
        return;
    }
    let radii = boxes_for_gauss(sigma.clamp(0.5, 120.0));
    let mut scratch = vec![0u8; buf.len()];

    for r in radii {
        if r == 0 {
            continue;
        }
        box_blur_h(buf, &mut scratch, w, h, r);
        box_blur_v(&scratch, buf, w, h, r);
    }
}

fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let diam = (r * 2 + 1) as f32;
    let inv = 1.0 / diam;

    for y in 0..h {
        let row = y * w * 4;
        let mut acc = [0i32; 4];

        // Initialize window centered at x = 0 with clamped left boundary
        for c in 0..4 {
            acc[c] = (src[row + c] as i32) * (r as i32 + 1);
        }
        for k in 1..=r {
            let x = k.min(w - 1);
            let idx = row + x * 4;
            for c in 0..4 {
                acc[c] += src[idx + c] as i32;
            }
        }

        for x in 0..w {
            let out_idx = row + x * 4;
            for c in 0..4 {
                dst[out_idx + c] = (acc[c] as f32 * inv).round().clamp(0.0, 255.0) as u8;
            }

            let remove_x = x.saturating_sub(r);
            let add_x = (x + r + 1).min(w - 1);
            let rem_idx = row + remove_x * 4;
            let add_idx = row + add_x * 4;
            for c in 0..4 {
                acc[c] += src[add_idx + c] as i32 - src[rem_idx + c] as i32;
            }
        }
    }
}

fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let diam = (r * 2 + 1) as f32;
    let inv = 1.0 / diam;
    let stride = w * 4;

    for x in 0..w {
        let col = x * 4;
        let mut acc = [0i32; 4];

        for c in 0..4 {
            acc[c] = (src[col + c] as i32) * (r as i32 + 1);
        }
        for k in 1..=r {
            let y = k.min(h - 1);
            let idx = y * stride + col;
            for c in 0..4 {
                acc[c] += src[idx + c] as i32;
            }
        }

        for y in 0..h {
            let out_idx = y * stride + col;
            for c in 0..4 {
                dst[out_idx + c] = (acc[c] as f32 * inv).round().clamp(0.0, 255.0) as u8;
            }

            let remove_y = y.saturating_sub(r);
            let add_y = (y + r + 1).min(h - 1);
            let rem_idx = remove_y * stride + col;
            let add_idx = add_y * stride + col;
            for c in 0..4 {
                acc[c] += src[add_idx + c] as i32 - src[rem_idx + c] as i32;
            }
        }
    }
}

fn apply_saturation_premultiplied_rgba(buf: &mut [u8], factor: f32) {
    let (chunks, _) = buf.as_chunks_mut::<4>();
    for px in chunks {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let af = a as f32 / 255.0;
        let r = (px[0] as f32 / af).min(255.0);
        let g = (px[1] as f32 / af).min(255.0);
        let b = (px[2] as f32 / af).min(255.0);

        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let nr = (luma + (r - luma) * factor).clamp(0.0, 255.0);
        let ng = (luma + (g - luma) * factor).clamp(0.0, 255.0);
        let nb = (luma + (b - luma) * factor).clamp(0.0, 255.0);

        px[0] = (nr * af).round().clamp(0.0, 255.0) as u8;
        px[1] = (ng * af).round().clamp(0.0, 255.0) as u8;
        px[2] = (nb * af).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_blur_smooths_sharp_step_without_border_darkening() {
        let w = 32;
        let h = 16;
        let mut buf = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) * 4;
                let v = if x < w / 2 { 20 } else { 240 };
                buf[idx] = v;
                buf[idx + 1] = v;
                buf[idx + 2] = v;
                buf[idx + 3] = 255;
            }
        }

        gaussian_approx_box_blur_rgba(&mut buf, w, h, 4.0);

        // Middle transition must be smoothed between 20 and 240
        let mid_idx = (8 * w + 16) * 4;
        assert!(
            buf[mid_idx] > 80 && buf[mid_idx] < 180,
            "mid={}",
            buf[mid_idx]
        );
        // Far right edge must remain bright (no dark border halo)
        let right_idx = (8 * w + (w - 1)) * 4;
        assert!(buf[right_idx] > 230, "right={}", buf[right_idx]);
        // Alpha remains opaque
        assert_eq!(buf[mid_idx + 3], 255);
    }

    #[test]
    fn saturation_zero_produces_grayscale() {
        let mut buf = vec![255, 0, 0, 255];
        apply_saturation_premultiplied_rgba(&mut buf, 0.0);
        assert_eq!(buf[0], buf[1]);
        assert_eq!(buf[1], buf[2]);
        assert_eq!(buf[3], 255);
    }
}
