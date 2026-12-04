use std::path::Path;

use anyhow::Result;
use xmltree::{Element, XMLNode};

use crate::presets::{OcclusionShape, Preset};
use crate::svg::assets::load_asset_as_data_uri_resized;

fn make_el(name: &str, attrs: &[(&str, String)]) -> Element {
    let mut el = Element::new(name);
    for (k, v) in attrs {
        el.attributes.insert((*k).to_string(), v.clone());
    }
    el
}

fn make_label(x: f32, y: f32, text: &str, bg: &str, fg: &str) -> Element {
    let mut group = Element::new("g");
    let approx_w = (text.len() as f32 * 7.6 + 16.0).max(70.0);
    group.children.push(XMLNode::Element(make_el(
        "rect",
        &[
            ("x", format!("{x:.1}")),
            ("y", format!("{y:.1}")),
            ("width", format!("{approx_w:.1}")),
            ("height", "20".into()),
            ("rx", "4".into()),
            ("fill", bg.into()),
            ("fill-opacity", "0.9".into()),
        ],
    )));

    let mut txt = make_el(
        "text",
        &[
            ("x", format!("{:.1}", x + 8.0)),
            ("y", format!("{:.1}", y + 14.0)),
            ("font-family", "Fira Code, Noto Sans".into()),
            ("font-size", "11".into()),
            ("font-weight", "700".into()),
            ("fill", fg.into()),
        ],
    );
    txt.children.push(XMLNode::Text(text.to_string()));
    group.children.push(XMLNode::Element(txt));
    group
}

pub fn append_guides_overlay(
    root: &mut Element,
    preset: &Preset,
    avatar_path: Option<&Path>,
    scale: f32,
) -> Result<()> {
    let mut guides = make_el("g", &[("id", "bannergen-guides".into())]);

    // Dimmed overlay outside the safe area using a path with evenodd fill rule
    let w = preset.width as f32;
    let h = preset.height as f32;
    let sa = preset.safe_area;
    let outer_path = format!(
        "M 0 0 H {w} V {h} H 0 Z M {x} {y} H {r} V {b} H {x} Z",
        x = sa.x,
        y = sa.y,
        r = sa.right(),
        b = sa.bottom()
    );
    guides.children.push(XMLNode::Element(make_el(
        "path",
        &[
            ("d", outer_path),
            ("fill", "#000000".into()),
            ("fill-opacity", "0.35".into()),
            ("fill-rule", "evenodd".into()),
        ],
    )));

    // Responsive viewports (e.g. YouTube Desktop/Tablet/Mobile or Facebook mobile width)
    for vp in &preset.viewports {
        guides.children.push(XMLNode::Element(make_el(
            "rect",
            &[
                ("x", format!("{:.1}", vp.rect.x)),
                ("y", format!("{:.1}", vp.rect.y)),
                ("width", format!("{:.1}", vp.rect.width)),
                ("height", format!("{:.1}", vp.rect.height)),
                ("fill", "none".into()),
                ("stroke", "#FACC15".into()),
                ("stroke-width", "2".into()),
                ("stroke-dasharray", "8 6".into()),
                ("stroke-opacity", "0.9".into()),
            ],
        )));
        guides.children.push(XMLNode::Element(make_label(
            vp.rect.x + 8.0,
            (vp.rect.y + 8.0).min(h - 24.0),
            &vp.label,
            "#713F12",
            "#FEF08A",
        )));
    }

    // Safe area boundary
    guides.children.push(XMLNode::Element(make_el(
        "rect",
        &[
            ("x", format!("{:.1}", sa.x)),
            ("y", format!("{:.1}", sa.y)),
            ("width", format!("{:.1}", sa.width)),
            ("height", format!("{:.1}", sa.height)),
            ("fill", "none".into()),
            ("stroke", "#22D3EE".into()),
            ("stroke-width", "2.5".into()),
            ("stroke-dasharray", "10 5".into()),
        ],
    )));
    let safe_label = format!("SAFE AREA {:.0}x{:.0}", sa.width, sa.height);
    let safe_label_w = (safe_label.len() as f32 * 7.6 + 16.0).max(70.0);
    guides.children.push(XMLNode::Element(make_label(
        (sa.right() - safe_label_w - 6.0).max(sa.x + 8.0),
        (sa.y - 24.0).max(4.0),
        &safe_label,
        "#083344",
        "#67E8F9",
    )));

    // Optional real avatar preview clipped into the first occlusion zone
    let eff_scale = scale.clamp(0.25, 4.0);
    let first_avatar_target = preset.avatar_occlusions.first().map(|z| match z.shape {
        OcclusionShape::Circle(c) => (
            (c.r * 2.0 * eff_scale).ceil().max(1.0) as u32,
            (c.r * 2.0 * eff_scale).ceil().max(1.0) as u32,
        ),
        OcclusionShape::Rect(r) => (
            (r.width * eff_scale).ceil().max(1.0) as u32,
            (r.height * eff_scale).ceil().max(1.0) as u32,
        ),
    });
    let avatar_uri = match avatar_path {
        Some(path) => {
            Some(load_asset_as_data_uri_resized(path, first_avatar_target, "cover")?.data_uri)
        }
        None => None,
    };

    for (idx, zone) in preset.avatar_occlusions.iter().enumerate() {
        match zone.shape {
            OcclusionShape::Circle(c) => {
                if idx == 0
                    && let Some(uri) = &avatar_uri
                {
                    let clip_id = "bannergen-guide-avatar-clip";
                    let mut defs = Element::new("defs");
                    let mut cp = make_el("clipPath", &[("id", clip_id.into())]);
                    cp.children.push(XMLNode::Element(make_el(
                        "circle",
                        &[
                            ("cx", format!("{:.1}", c.cx)),
                            ("cy", format!("{:.1}", c.cy)),
                            ("r", format!("{:.1}", c.r)),
                        ],
                    )));
                    defs.children.push(XMLNode::Element(cp));
                    guides.children.push(XMLNode::Element(defs));

                    guides.children.push(XMLNode::Element(make_el(
                        "image",
                        &[
                            ("x", format!("{:.1}", c.cx - c.r)),
                            ("y", format!("{:.1}", c.cy - c.r)),
                            ("width", format!("{:.1}", c.r * 2.0)),
                            ("height", format!("{:.1}", c.r * 2.0)),
                            ("href", uri.clone()),
                            ("preserveAspectRatio", "xMidYMid slice".into()),
                            ("clip-path", format!("url(#{clip_id})")),
                        ],
                    )));
                }

                guides.children.push(XMLNode::Element(make_el(
                    "circle",
                    &[
                        ("cx", format!("{:.1}", c.cx)),
                        ("cy", format!("{:.1}", c.cy)),
                        ("r", format!("{:.1}", c.r)),
                        ("fill", "#F43F5E".into()),
                        (
                            "fill-opacity",
                            if idx == 0 && avatar_uri.is_some() {
                                "0.18".into()
                            } else {
                                "0.32".into()
                            },
                        ),
                        ("stroke", "#FB7185".into()),
                        ("stroke-width", "3".into()),
                        (
                            "stroke-dasharray",
                            if idx == 0 {
                                "none".into()
                            } else {
                                "6 4".into()
                            },
                        ),
                    ],
                )));
                guides.children.push(XMLNode::Element(make_label(
                    (c.cx - 60.0).max(8.0),
                    (c.cy - c.r - 24.0 - (idx as f32 * 24.0)).max(6.0),
                    &zone.label,
                    "#881337",
                    "#FECDD3",
                )));
            }
            OcclusionShape::Rect(r) => {
                if idx == 0
                    && let Some(uri) = &avatar_uri
                {
                    guides.children.push(XMLNode::Element(make_el(
                        "image",
                        &[
                            ("x", format!("{:.1}", r.x)),
                            ("y", format!("{:.1}", r.y)),
                            ("width", format!("{:.1}", r.width)),
                            ("height", format!("{:.1}", r.height)),
                            ("href", uri.clone()),
                            ("preserveAspectRatio", "xMidYMid slice".into()),
                        ],
                    )));
                }
                guides.children.push(XMLNode::Element(make_el(
                    "rect",
                    &[
                        ("x", format!("{:.1}", r.x)),
                        ("y", format!("{:.1}", r.y)),
                        ("width", format!("{:.1}", r.width)),
                        ("height", format!("{:.1}", r.height)),
                        ("rx", "8".into()),
                        ("fill", "#F43F5E".into()),
                        ("fill-opacity", "0.32".into()),
                        ("stroke", "#FB7185".into()),
                        ("stroke-width", "2.5".into()),
                    ],
                )));
                guides.children.push(XMLNode::Element(make_label(
                    r.x,
                    (r.y - 24.0).max(4.0),
                    &zone.label,
                    "#881337",
                    "#FECDD3",
                )));
            }
        }
    }

    root.children.push(XMLNode::Element(guides));
    Ok(())
}
