use std::collections::HashMap;

use resvg::usvg::{Group, Node, Tree};

use crate::presets::{Preset, Rect};
use crate::svg::compiler::{RenderWarning, TrackedSlot};

fn node_true_abs_bbox(node: &Node) -> Option<Rect> {
    match node {
        Node::Image(img) => {
            let local =
                resvg::usvg::Rect::from_xywh(0.0, 0.0, img.size().width(), img.size().height())?;
            let bb = local.transform(img.abs_transform())?;
            Some(Rect::new(bb.x(), bb.y(), bb.width(), bb.height()))
        }
        Node::Group(g) => {
            // usvg wraps <image> in a Group carrying the <image>'s id; avoid usvg's double-offset bug.
            if g.children().len() == 1
                && let Node::Image(_) = &g.children()[0]
            {
                return node_true_abs_bbox(&g.children()[0]);
            }
            let bb = g.abs_bounding_box();
            Some(Rect::new(bb.x(), bb.y(), bb.width(), bb.height()))
        }
        Node::Text(t) => {
            // Use flattened glyph outline bbox (real ink bounds) transformed into canvas coords,
            // rather than em-box font metrics, so normal line leading doesn't trigger false SLOT_OVERLAP.
            let bb = t
                .flattened()
                .bounding_box()
                .transform(t.abs_transform())
                .unwrap_or_else(|| t.abs_bounding_box());
            Some(Rect::new(bb.x(), bb.y(), bb.width(), bb.height()))
        }
        other => {
            let bb = other.abs_bounding_box();
            Some(Rect::new(bb.x(), bb.y(), bb.width(), bb.height()))
        }
    }
}

fn collect_bboxes(group: &Group, out: &mut HashMap<String, Rect>) {
    for node in group.children() {
        let id = node.id();
        if !id.is_empty()
            && let Some(rect) = node_true_abs_bbox(node)
        {
            out.insert(id.to_string(), rect);
        }
        if let Node::Group(sub) = node {
            collect_bboxes(sub, out);
        }
    }
}

pub fn check_geometry(
    tree: &Tree,
    preset: &Preset,
    tracked_slots: &[TrackedSlot],
) -> Vec<RenderWarning> {
    let mut bboxes = HashMap::new();
    collect_bboxes(tree.root(), &mut bboxes);

    let mut warnings = Vec::new();
    let tolerance = 3.0;

    for tracked in tracked_slots {
        let Some(rect) = bboxes.get(&tracked.node_id) else {
            continue;
        };
        if rect.width <= 0.0 || rect.height <= 0.0 {
            continue;
        }

        if !preset.safe_area.contains_with_tolerance(rect, tolerance) {
            warnings.push(RenderWarning {
                code: "EXCEEDS_SAFE_AREA".into(),
                slot: Some(tracked.slot_name.clone()),
                message: format!(
                    "Slot '{}' bounding box ({:.0},{:.0} {:.0}x{:.0}) extends outside safe area ({:.0},{:.0} {:.0}x{:.0})",
                    tracked.slot_name,
                    rect.x,
                    rect.y,
                    rect.width,
                    rect.height,
                    preset.safe_area.x,
                    preset.safe_area.y,
                    preset.safe_area.width,
                    preset.safe_area.height
                ),
            });
        }

        for zone in &preset.avatar_occlusions {
            if zone.shape.intersects_rect(rect) {
                let overlap = zone.shape.overlap_pixels(rect);
                if overlap > 2.0 {
                    let code = format!(
                        "OVERLAPS_AVATAR_{}",
                        zone.device.to_ascii_uppercase().replace('-', "_")
                    );
                    warnings.push(RenderWarning {
                        code,
                        slot: Some(tracked.slot_name.clone()),
                        message: format!(
                            "Slot '{}' overlaps {} by ~{:.0}px",
                            tracked.slot_name, zone.label, overlap
                        ),
                    });
                }
            }
        }
    }

    // Detect unintended collisions between distinct foreground slots (e.g. 2-line headline
    // colliding with subheadline or logo in custom templates).
    let slot_rects: Vec<(&TrackedSlot, Rect)> = tracked_slots
        .iter()
        .filter_map(|t| {
            let r = *bboxes.get(&t.node_id)?;
            if r.width > 0.0 && r.height > 0.0 {
                Some((t, r))
            } else {
                None
            }
        })
        .collect();

    for i in 0..slot_rects.len() {
        for j in (i + 1)..slot_rects.len() {
            let (a, ra) = slot_rects[i];
            let (b, rb) = slot_rects[j];
            if a.node_id == b.node_id {
                continue;
            }
            if let Some(inter) = ra.intersection(&rb)
                && inter.width > 3.0
                && inter.height > 3.0
            {
                warnings.push(RenderWarning {
                    code: "SLOT_OVERLAP".into(),
                    slot: Some(a.slot_name.clone()),
                    message: format!(
                        "Slot '{}' overlaps slot '{}' by ~{:.0}x{:.0}px",
                        a.slot_name, b.slot_name, inter.width, inter.height
                    ),
                });
            }
        }
    }

    warnings
}
