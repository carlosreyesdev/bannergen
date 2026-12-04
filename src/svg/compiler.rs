use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use cosmic_text::FontSystem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use xmltree::{Element, EmitterConfig, XMLNode};

use crate::brand::{FontStyle, LoadedBrand};
use crate::fonts::{build_cosmic_font_system, resolve_brand_fonts};
use crate::presets::{Preset, Rect};
use crate::svg::assets::load_asset_as_data_uri_resized;
use crate::svg::effects::{
    build_noise_filter, clone_shape_geometry, encode_blurred_backdrop_data_uri,
    render_svg_to_pixmap,
};
use crate::svg::guides::append_guides_overlay;
use crate::svg::text::{
    FitMode, LetterSpacingSpec, TextLayoutRequest, apply_text_transform, layout_text,
};
use crate::templates::LoadedTemplate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenderWarning {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct RenderData {
    pub slots: BTreeMap<String, String>,
    pub assets: BTreeMap<String, PathBuf>,
    pub guides: bool,
    pub avatar: Option<PathBuf>,
    pub offline: bool,
    /// Target output pixel scale multiplier (default: 1.0; e.g. 2.0 for @2x HiDPI).
    pub scale: f32,
}

impl Default for RenderData {
    fn default() -> Self {
        Self {
            slots: BTreeMap::new(),
            assets: BTreeMap::new(),
            guides: false,
            avatar: None,
            offline: false,
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrackedSlot {
    pub node_id: String,
    pub slot_name: String,
}

#[derive(Debug, Clone)]
pub struct CompiledSvg {
    pub svg: String,
    pub warnings: Vec<RenderWarning>,
    pub tracked_slots: Vec<TrackedSlot>,
    pub resolved_font_files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy)]
struct RegionTransform {
    tx: f32,
    ty: f32,
    scale: f32,
}

impl Default for RegionTransform {
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BackdropRequest {
    sigma_px: f32,
    saturate: f32,
}

struct CompileCtx<'a> {
    brand: &'a LoadedBrand,
    template: &'a LoadedTemplate,
    preset: &'a Preset,
    data: &'a RenderData,
    slot_defaults: BTreeMap<String, String>,
    font_system: FontSystem,
    warnings: Vec<RenderWarning>,
    tracked_slots: Vec<TrackedSlot>,
    generated_defs: Vec<Element>,
    clip_counter: usize,
    noise_counter: usize,
    backdrop_requests: BTreeMap<String, BackdropRequest>,
}

impl<'a> CompileCtx<'a> {
    fn resolve_text_slot(&self, slot_id: &str) -> Option<String> {
        if let Some(val) = self.data.slots.get(slot_id) {
            return Some(val.clone());
        }
        self.slot_defaults.get(slot_id).cloned()
    }

    fn has_truthy_condition(&self, key: &str) -> bool {
        if let Some(val) = self.data.slots.get(key) {
            return !val.trim().is_empty();
        }
        if self.data.assets.contains_key(key) {
            return true;
        }
        if self.brand.resolve_asset(key).is_some() {
            return true;
        }
        if let Some(default) = self.slot_defaults.get(key) {
            return !default.trim().is_empty();
        }
        false
    }

    fn evaluate_condition(&self, expr: &str) -> bool {
        let trimmed = expr.trim();
        if let Some(negated) = trimmed.strip_prefix('!') {
            !self.has_truthy_condition(negated.trim())
        } else {
            self.has_truthy_condition(trimmed)
        }
    }

    fn process_element(
        &mut self,
        el: &mut Element,
        in_background: bool,
        current_transform: RegionTransform,
    ) -> Result<(bool, Option<Element>, Option<Element>)> {
        // 1. Conditional visibility via data-if (supports "key" or "!key")
        if let Some(cond_expr) = el.attributes.get("data-if").cloned()
            && !self.evaluate_condition(&cond_expr)
        {
            return Ok((false, None, None));
        }

        // 2. Brand color tokens
        if let Some(token) = el.attributes.get("data-brand-fill").cloned() {
            el.attributes
                .insert("fill".to_string(), self.brand.resolve_color(&token));
        }
        if let Some(token) = el.attributes.get("data-brand-stroke").cloned() {
            el.attributes
                .insert("stroke".to_string(), self.brand.resolve_color(&token));
        }
        if let Some(token) = el.attributes.get("data-brand-stop-color").cloned() {
            el.attributes
                .insert("stop-color".to_string(), self.brand.resolve_color(&token));
        }
        if let Some(token) = el.attributes.get("data-brand-flood-color").cloned() {
            el.attributes
                .insert("flood-color".to_string(), self.brand.resolve_color(&token));
        }
        if let Some(token) = el.attributes.get("data-brand-lighting-color").cloned() {
            el.attributes.insert(
                "lighting-color".to_string(),
                self.brand.resolve_color(&token),
            );
        }

        // 3. Region layout transforms (background full-bleed vs content anchored inside preset safe_area)
        let mut child_in_background = in_background;
        let mut child_transform = current_transform;
        if let Some(region) = el.attributes.get("data-region").cloned() {
            let vb = self.template.manifest.view_box;
            let tpl_w = vb[2].max(1.0);
            let tpl_h = vb[3].max(1.0);
            let pw = self.preset.width as f32;
            let ph = self.preset.height as f32;

            match region.as_str() {
                "background" => {
                    child_in_background = true;
                    // Uniform cover scaling preserves aspect ratio of circles, dots, and diagonals.
                    let scale = (pw / tpl_w).max(ph / tpl_h);
                    let scaled_w = tpl_w * scale;
                    let scaled_h = tpl_h * scale;
                    let tx = ((pw - scaled_w) * 0.5 - vb[0] * scale).round();
                    let ty = ((ph - scaled_h) * 0.5 - vb[1] * scale).round();
                    let transform = format!("translate({tx:.2}, {ty:.2}) scale({scale:.6})");
                    prepend_transform(el, &transform);
                    child_transform = RegionTransform { tx, ty, scale };
                }
                "content" => {
                    child_in_background = false;
                    let cbox = self
                        .template
                        .manifest
                        .content_box
                        .unwrap_or(Rect::new(vb[0], vb[1], tpl_w, tpl_h));
                    let sa = self.preset.safe_area;
                    let raw_scale = (sa.width / cbox.width).min(sa.height / cbox.height);
                    // Snap tiny upward micro-scales (1.00..=1.05) cleanly to 1.0 so strokes & text
                    // stay pixel-crisp while remaining strictly inside safe_area.
                    let scale = if (1.0..=1.05).contains(&raw_scale) {
                        1.0
                    } else {
                        raw_scale
                    };
                    let scaled_w = cbox.width * scale;
                    let scaled_h = cbox.height * scale;
                    let tx = (sa.x + (sa.width - scaled_w) * 0.5 - cbox.x * scale).round();
                    let ty = (sa.y + (sa.height - scaled_h) * 0.5 - cbox.y * scale).round();
                    let transform = format!("translate({tx:.2}, {ty:.2}) scale({scale:.6})");
                    prepend_transform(el, &transform);
                    el.attributes
                        .insert("__bannergen_content".to_string(), "1".to_string());
                    child_transform = RegionTransform { tx, ty, scale };
                }
                _ => {}
            }
        }

        // 4. Text slot compilation (cosmic-text line wrapping & auto-fit)
        if el.name == "text"
            && let Some(slot_id) = el.attributes.get("data-slot").cloned()
        {
            self.compile_text_slot(el, &slot_id, child_in_background);
        }

        // 5. Image / brand asset slot embedding
        if el.name == "image" {
            if let Some(slot_id) = el.attributes.get("data-asset-slot").cloned() {
                if let Some(path) = self.data.assets.get(&slot_id).cloned() {
                    self.compile_image_slot(
                        el,
                        &slot_id,
                        &path,
                        child_in_background,
                        child_transform.scale,
                    )?;
                } else {
                    return Ok((false, None, None));
                }
            } else if let Some(brand_key) = el.attributes.get("data-brand-asset").cloned() {
                if let Some(path) = self.brand.resolve_asset(&brand_key) {
                    self.compile_image_slot(
                        el,
                        &brand_key,
                        &path,
                        child_in_background,
                        child_transform.scale,
                    )?;
                } else {
                    return Ok((false, None, None));
                }
            }
        }

        // 5b. Glassmorphism backdrop blur (generates clipped backdrop placeholder before this element)
        let mut before_sibling = None;
        if let Some(blur_raw) = el.attributes.get("data-backdrop-blur").cloned()
            && let Ok(radius_tpl) = blur_raw.trim().trim_end_matches("px").parse::<f32>()
            && radius_tpl > 0.0
        {
            let saturate: f32 = el
                .attributes
                .get("data-backdrop-saturate")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(1.0)
                .clamp(0.0, 3.0);

            let sigma_px = (radius_tpl * current_transform.scale).clamp(0.5, 120.0);
            let key = format!(
                "s{}_sat{}",
                (sigma_px * 10.0).round() as u32,
                (saturate * 100.0).round() as u32
            );
            self.backdrop_requests
                .entry(key.clone())
                .or_insert(BackdropRequest { sigma_px, saturate });

            self.clip_counter += 1;
            let clip_id = format!("bannergen-backdrop-clip-{}", self.clip_counter);
            let mut cp = Element::new("clipPath");
            cp.attributes.insert("id".into(), clip_id.clone());
            cp.children
                .push(XMLNode::Element(clone_shape_geometry(el)));
            self.generated_defs.push(cp);

            let scale = current_transform.scale.max(1e-5);
            let inv_x = -current_transform.tx / scale;
            let inv_y = -current_transform.ty / scale;
            let inv_w = self.preset.width as f32 / scale;
            let inv_h = self.preset.height as f32 / scale;

            let mut img = Element::new("image");
            img.attributes.insert("x".into(), format!("{inv_x:.3}"));
            img.attributes.insert("y".into(), format!("{inv_y:.3}"));
            img.attributes.insert("width".into(), format!("{inv_w:.3}"));
            img.attributes
                .insert("height".into(), format!("{inv_h:.3}"));
            img.attributes
                .insert("preserveAspectRatio".into(), "none".into());
            img.attributes
                .insert("clip-path".into(), format!("url(#{clip_id})"));
            img.attributes
                .insert("__bannergen_backdrop_key".into(), key);

            before_sibling = Some(img);
        }

        // 5c. Procedural grain / noise overlay via data-noise="<0.0..1.0>"
        let mut after_sibling = None;
        if let Some(noise_raw) = el.attributes.get("data-noise").cloned()
            && let Ok(amount) = noise_raw.trim().parse::<f32>()
            && amount > 0.0
        {
            let clamped = amount.clamp(0.0, 1.0);
            let freq: f32 = el
                .attributes
                .get("data-noise-frequency")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0.75);
            let seed: u32 = el
                .attributes
                .get("data-noise-seed")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(2);

            self.noise_counter += 1;
            let filter_id = format!("bannergen-noise-{}", self.noise_counter);
            self.generated_defs
                .push(build_noise_filter(&filter_id, freq, seed));

            let has_visible_fill = el
                .attributes
                .get("fill")
                .map(|v| {
                    let t = v.trim();
                    !t.is_empty()
                        && !t.eq_ignore_ascii_case("none")
                        && !t.eq_ignore_ascii_case("transparent")
                })
                .unwrap_or(false);
            let has_visible_stroke = el
                .attributes
                .get("stroke")
                .map(|v| {
                    let t = v.trim();
                    !t.is_empty()
                        && !t.eq_ignore_ascii_case("none")
                        && !t.eq_ignore_ascii_case("transparent")
                })
                .unwrap_or(false);

            if has_visible_fill || has_visible_stroke || before_sibling.is_some() {
                let mut noise_el = clone_shape_geometry(el);
                noise_el.attributes.insert("fill".into(), "#808080".into());
                noise_el
                    .attributes
                    .insert("opacity".into(), format!("{clamped:.3}"));
                noise_el
                    .attributes
                    .insert("filter".into(), format!("url(#{filter_id})"));
                after_sibling = Some(noise_el);
            } else {
                el.attributes.insert("fill".into(), "#808080".into());
                el.attributes
                    .insert("opacity".into(), format!("{clamped:.3}"));
                el.attributes
                    .insert("filter".into(), format!("url(#{filter_id})"));
            }
        }

        // 6. Recurse children
        let mut next_children = Vec::with_capacity(el.children.len());
        let children = std::mem::take(&mut el.children);
        for node in children {
            match node {
                XMLNode::Element(mut child) => {
                    let (keep, before, after) = self.process_element(
                        &mut child,
                        child_in_background,
                        child_transform,
                    )?;
                    if keep {
                        if let Some(b) = before {
                            next_children.push(XMLNode::Element(b));
                        }
                        next_children.push(XMLNode::Element(child));
                        if let Some(a) = after {
                            next_children.push(XMLNode::Element(a));
                        }
                    }
                }
                other => next_children.push(other),
            }
        }
        el.children = next_children;

        // 7. Strip internal data-* attributes for clean output SVG
        el.attributes.retain(|k, _| !k.starts_with("data-"));

        Ok((true, before_sibling, after_sibling))
    }

    fn compile_text_slot(&mut self, el: &mut Element, slot_id: &str, in_background: bool) {
        let fallback_text = extract_plain_text(el);
        let raw_text = self
            .resolve_text_slot(slot_id)
            .unwrap_or(fallback_text)
            .trim()
            .to_string();

        let text = apply_text_transform(
            &raw_text,
            el.attributes.get("data-text-transform").map(String::as_str),
        );

        if text.is_empty() {
            el.children.clear();
            return;
        }

        let font_role = el
            .attributes
            .get("data-font")
            .map(String::as_str)
            .unwrap_or("body");
        let font_spec = self.brand.font_for_role(font_role);
        let font_family = font_spec.family.clone();
        let weight = font_spec.weight.unwrap_or(match font_role {
            "display" | "heading" => 700,
            _ => 400,
        });
        let svg_italic = el
            .attributes
            .get("font-style")
            .map(|s| s.eq_ignore_ascii_case("italic") || s.eq_ignore_ascii_case("oblique"))
            .unwrap_or(false);
        let font_style = if svg_italic || font_spec.style == FontStyle::Italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        let letter_spacing =
            LetterSpacingSpec::parse(el.attributes.get("letter-spacing").map(String::as_str));

        let initial_size: f32 = el
            .attributes
            .get("font-size")
            .and_then(|v| v.trim_end_matches("px").parse().ok())
            .unwrap_or(32.0);
        let min_size: f32 = el
            .attributes
            .get("data-min-size")
            .and_then(|v| v.parse().ok())
            .unwrap_or((initial_size * 0.55).max(12.0));
        let max_width: f32 = el
            .attributes
            .get("data-max-width")
            .and_then(|v| v.parse().ok())
            .unwrap_or(800.0);
        let max_lines: usize = el
            .attributes
            .get("data-max-lines")
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);
        let line_height_multiplier: f32 = el
            .attributes
            .get("data-line-height")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.2);
        let fit_mode = FitMode::parse(el.attributes.get("data-fit").map(String::as_str));

        let req = TextLayoutRequest {
            text,
            font_family: font_family.clone(),
            weight,
            style: font_style,
            letter_spacing,
            initial_size,
            min_size,
            max_width,
            max_lines,
            line_height_multiplier,
            fit_mode,
        };

        let result = layout_text(&mut self.font_system, &req);

        if result.truncated {
            self.warnings.push(RenderWarning {
                code: "TEXT_TRUNCATED".into(),
                slot: Some(slot_id.to_string()),
                message: format!(
                    "Slot '{slot_id}' exceeded maxLines ({max_lines}) at minSize ({min_size:.0}px) and was truncated with ellipsis"
                ),
            });
        }

        let node_id = format!("slot-{slot_id}");
        el.attributes.insert("id".into(), node_id.clone());
        if !in_background {
            self.tracked_slots.push(TrackedSlot {
                node_id,
                slot_name: slot_id.to_string(),
            });
        }

        el.attributes
            .insert("font-family".into(), format!("{font_family}, Noto Sans"));
        el.attributes
            .insert("font-weight".into(), weight.to_string());
        if font_style == FontStyle::Italic {
            el.attributes
                .insert("font-style".into(), "italic".to_string());
        }
        el.attributes
            .insert("font-size".into(), format!("{:.1}", result.font_size));

        let x_attr = el
            .attributes
            .get("x")
            .cloned()
            .unwrap_or_else(|| "0".to_string());

        el.children.clear();
        for (idx, line) in result.lines.iter().enumerate() {
            let mut tspan = Element::new("tspan");
            tspan.attributes.insert("x".into(), x_attr.clone());
            if idx > 0 {
                tspan
                    .attributes
                    .insert("dy".into(), format!("{:.1}", result.line_height));
            }
            tspan.children.push(XMLNode::Text(line.clone()));
            el.children.push(XMLNode::Element(tspan));
        }
    }

    fn compile_image_slot(
        &mut self,
        el: &mut Element,
        slot_id: &str,
        path: &Path,
        in_background: bool,
        region_scale: f32,
    ) -> Result<()> {
        let target_w: f32 = el
            .attributes
            .get("width")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        let target_h: f32 = el
            .attributes
            .get("height")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);

        let fit = el
            .attributes
            .get("data-fit")
            .map(String::as_str)
            .unwrap_or("cover");

        // Keep raster assets at >=2x logical resolution (or target output scale when >=2x)
        // so both SSAA 2x->1x downscaling and Retina SVG viewing stay crisp without tiny-skia aliasing.
        let asset_scale = self.data.scale.clamp(0.25, 4.0).max(2.0);
        let target_px = if target_w > 0.0 && target_h > 0.0 {
            Some((
                (target_w * region_scale * asset_scale).ceil().max(1.0) as u32,
                (target_h * region_scale * asset_scale).ceil().max(1.0) as u32,
            ))
        } else {
            None
        };

        let embedded = load_asset_as_data_uri_resized(path, target_px, fit)
            .with_context(|| format!("Failed to embed asset for slot '{slot_id}'"))?;

        if let Some((iw, ih)) = embedded.intrinsic_size
            && ((iw as f32) < target_w * 0.75 || (ih as f32) < target_h * 0.75)
        {
            self.warnings.push(RenderWarning {
                code: "LOW_RES_ASSET".into(),
                slot: Some(slot_id.to_string()),
                message: format!(
                    "Asset for slot '{slot_id}' is {iw}x{ih}px, smaller than target slot ({target_w:.0}x{target_h:.0}px)"
                ),
            });
        }

        let par = match fit {
            "contain" => "xMidYMid meet",
            "stretch" => "none",
            _ => "xMidYMid slice",
        };
        el.attributes
            .insert("preserveAspectRatio".into(), par.into());
        el.attributes.insert("href".into(), embedded.data_uri);

        if let Some(radius) = el
            .attributes
            .get("data-radius")
            .and_then(|v| v.parse::<f32>().ok())
            && radius > 0.0
        {
            self.clip_counter += 1;
            let clip_id = format!("bannergen-clip-{slot_id}-{}", self.clip_counter);
            let x = el
                .attributes
                .get("x")
                .cloned()
                .unwrap_or_else(|| "0".into());
            let y = el
                .attributes
                .get("y")
                .cloned()
                .unwrap_or_else(|| "0".into());
            let width = el
                .attributes
                .get("width")
                .cloned()
                .unwrap_or_else(|| "0".into());
            let height = el
                .attributes
                .get("height")
                .cloned()
                .unwrap_or_else(|| "0".into());

            let mut cp = Element::new("clipPath");
            cp.attributes.insert("id".into(), clip_id.clone());
            let mut rect = Element::new("rect");
            rect.attributes.insert("x".into(), x);
            rect.attributes.insert("y".into(), y);
            rect.attributes.insert("width".into(), width);
            rect.attributes.insert("height".into(), height);
            rect.attributes.insert("rx".into(), format!("{radius:.1}"));
            rect.attributes.insert("ry".into(), format!("{radius:.1}"));
            cp.children.push(XMLNode::Element(rect));
            self.generated_defs.push(cp);
            el.attributes
                .insert("clip-path".into(), format!("url(#{clip_id})"));
        }

        let node_id = format!("slot-asset-{slot_id}");
        el.attributes.insert("id".into(), node_id.clone());
        if !in_background {
            self.tracked_slots.push(TrackedSlot {
                node_id,
                slot_name: slot_id.to_string(),
            });
        }

        Ok(())
    }
}

fn prepend_transform(el: &mut Element, new_transform: &str) {
    match el.attributes.get("transform").cloned() {
        Some(existing) if !existing.trim().is_empty() => {
            el.attributes
                .insert("transform".into(), format!("{new_transform} {existing}"));
        }
        _ => {
            el.attributes
                .insert("transform".into(), new_transform.to_string());
        }
    }
}

fn extract_plain_text(el: &Element) -> String {
    let mut buf = String::new();
    for child in &el.children {
        match child {
            XMLNode::Text(t) => buf.push_str(t),
            XMLNode::Element(sub) => buf.push_str(&extract_plain_text(sub)),
            _ => {}
        }
    }
    buf
}

fn strip_content_and_placeholders(el: &mut Element) {
    let children = std::mem::take(&mut el.children);
    let mut kept = Vec::with_capacity(children.len());
    for node in children {
        match node {
            XMLNode::Element(mut child) => {
                if child.attributes.contains_key("__bannergen_content")
                    || child.attributes.contains_key("__bannergen_backdrop_key")
                {
                    continue;
                }
                strip_content_and_placeholders(&mut child);
                kept.push(XMLNode::Element(child));
            }
            other => kept.push(other),
        }
    }
    el.children = kept;
}

fn finalize_backdrop_placeholders(el: &mut Element, uris: &BTreeMap<String, String>) {
    el.attributes.remove("__bannergen_content");
    if let Some(key) = el.attributes.remove("__bannergen_backdrop_key")
        && let Some(uri) = uris.get(&key)
    {
        el.attributes.insert("href".into(), uri.clone());
    }
    for node in &mut el.children {
        if let XMLNode::Element(child) = node {
            finalize_backdrop_placeholders(child, uris);
        }
    }
}

fn serialize_svg_element(root: &Element) -> Result<String> {
    let mut out_bytes = Vec::new();
    let cfg = EmitterConfig::new()
        .perform_indent(true)
        .write_document_declaration(false);
    root.write_with_config(&mut out_bytes, cfg)?;
    Ok(String::from_utf8(out_bytes)?)
}

pub fn compile_svg(
    brand: &LoadedBrand,
    template: &LoadedTemplate,
    preset: &Preset,
    data: &RenderData,
) -> Result<CompiledSvg> {
    let mut root = Element::parse(template.svg_source.as_bytes()).with_context(|| {
        format!(
            "Failed to parse SVG for template '{}'",
            template.manifest.id
        )
    })?;

    root.attributes
        .insert("width".into(), preset.width.to_string());
    root.attributes
        .insert("height".into(), preset.height.to_string());
    root.attributes.insert(
        "viewBox".into(),
        format!("0 0 {} {}", preset.width, preset.height),
    );

    let (resolved_font_files, font_warnings) = resolve_brand_fonts(brand, data.offline);
    let font_system = build_cosmic_font_system(&resolved_font_files);
    let initial_warnings: Vec<RenderWarning> = font_warnings
        .into_iter()
        .map(|message| RenderWarning {
            code: "FONT_RESOLVE_WARNING".into(),
            slot: None,
            message,
        })
        .collect();

    let mut ctx = CompileCtx {
        brand,
        template,
        preset,
        data,
        slot_defaults: template.slot_defaults(),
        font_system,
        warnings: initial_warnings,
        tracked_slots: Vec::new(),
        generated_defs: Vec::new(),
        clip_counter: 0,
        noise_counter: 0,
        backdrop_requests: BTreeMap::new(),
    };

    ctx.process_element(&mut root, false, RegionTransform::default())?;

    if !ctx.generated_defs.is_empty() {
        if let Some(defs) = root.get_mut_child("defs") {
            for def in ctx.generated_defs {
                defs.children.push(XMLNode::Element(def));
            }
        } else {
            let mut defs = Element::new("defs");
            for def in ctx.generated_defs {
                defs.children.push(XMLNode::Element(def));
            }
            root.children.insert(0, XMLNode::Element(defs));
        }
    }

    if !ctx.backdrop_requests.is_empty() {
        let backdrop_scale = data.scale.clamp(0.25, 4.0);
        let mut bg_root = root.clone();
        strip_content_and_placeholders(&mut bg_root);
        let bg_svg = serialize_svg_element(&bg_root)?;
        let bg_pixmap = render_svg_to_pixmap(
            &bg_svg,
            preset.width,
            preset.height,
            backdrop_scale,
            &resolved_font_files,
        )?;

        let mut backdrop_uris = BTreeMap::new();
        for (key, req) in &ctx.backdrop_requests {
            let uri = encode_blurred_backdrop_data_uri(
                &bg_pixmap,
                req.sigma_px * backdrop_scale,
                req.saturate,
            )?;
            backdrop_uris.insert(key.clone(), uri);
        }
        finalize_backdrop_placeholders(&mut root, &backdrop_uris);
    } else {
        finalize_backdrop_placeholders(&mut root, &BTreeMap::new());
    }

    if data.guides {
        append_guides_overlay(&mut root, preset, data.avatar.as_deref(), data.scale)?;
    }

    let svg = serialize_svg_element(&root)?;

    Ok(CompiledSvg {
        svg,
        warnings: ctx.warnings,
        tracked_slots: ctx.tracked_slots,
        resolved_font_files,
    })
}
