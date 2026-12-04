use std::collections::HashMap;

use resvg::usvg::{Group, Node, Tree};

use crate::presets::{Preset, Rect};
use crate::svg::compiler::{RenderWarning, TrackedSlot};

fn node_true_abs_bbox(node: &Node) -> Option<Rect> {
    match node {
        Node::Image(img) => {
            let local = resvg::usvg::Rect::from_xywh(
                0.0,
                0.0,
                img.size().width(),
                img.size().height(),
            )?;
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

    warnings
}
