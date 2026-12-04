use std::collections::BTreeMap;
use std::path::Path;

use bannergen::brand::LoadedBrand;
use bannergen::presets::{all_presets, get_preset};
use bannergen::render::{OutputFormat, render_banner};
use bannergen::svg::compiler::RenderData;
use bannergen::templates::{list_templates, load_template};
use tempfile::tempdir;

#[test]
fn all_presets_have_safe_area_within_canvas() {
    for preset in all_presets() {
        let sa = preset.safe_area;
        assert!(sa.x >= 0.0 && sa.y >= 0.0, "negative safe_area on {}", preset.id);
        assert!(
            sa.right() <= preset.width as f32 + 0.01 && sa.bottom() <= preset.height as f32 + 0.01,
            "safe_area exceeds canvas on {}",
            preset.id
        );
    }
}

#[test]
fn example_brand_validates_with_good_contrast() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let report = brand.validate();
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(report.warnings.is_empty(), "warnings: {:?}", report.warnings);
    assert!(report.contrast_checks.iter().all(|c| c.passes));
}

#[test]
fn all_builtin_templates_render_png_svg_webp_jpg_cleanly() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    for tpl in list_templates().unwrap() {
        let data = RenderData {
            slots: BTreeMap::from([("headline".into(), "Deterministic banners".into())]),
            assets: BTreeMap::new(),
            guides: false,
            avatar: None,
        };
        let report = render_banner(
            &brand,
            &tpl,
            &preset,
            &data,
            &[
                OutputFormat::Png,
                OutputFormat::Svg,
                OutputFormat::Webp,
                OutputFormat::Jpg,
            ],
            dir.path(),
            Some(&tpl.manifest.id),
        )
        .unwrap();

        assert_eq!(report.outputs.len(), 4);
        assert!(
            report.warnings.is_empty(),
            "unexpected warnings on template {}: {:?}",
            tpl.manifest.id,
            report.warnings
        );

        let png_path = dir.path().join(format!("{}.png", tpl.manifest.id));
        let (w, h) = image::image_dimensions(&png_path).unwrap();
        assert_eq!((w, h), (preset.width, preset.height));
    }
}

#[test]
fn long_text_emits_truncation_warning() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let tpl = load_template("personal-brand").unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    let very_long = "Building deterministic open source developer tools and workflows for autonomous coding agents across every social platform imaginable right now".to_string();
    let data = RenderData {
        slots: BTreeMap::from([("headline".into(), very_long)]),
        assets: BTreeMap::new(),
        guides: false,
        avatar: None,
    };

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &data,
        &[OutputFormat::Svg],
        dir.path(),
        Some("truncated"),
    )
    .unwrap();

    assert!(
        report.warnings.iter().any(|w| w.code == "TEXT_TRUNCATED"),
        "expected TEXT_TRUNCATED warning, got: {:?}",
        report.warnings
    );
}

#[test]
fn geometry_inspector_catches_avatar_overlap() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    // Custom SVG placing text right on top of X's bottom-left avatar zone (cx=175, cy=485, r=145)
    let bad_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1500 500" width="1500" height="500">
      <rect x="0" y="0" width="1500" height="500" data-brand-fill="background" fill="#020617" />
      <text x="80" y="450" font-size="48" data-slot="headline" data-font="heading" data-max-width="500" data-max-lines="1" data-brand-fill="text" fill="#FFFFFF">Hidden behind avatar</text>
    </svg>"##;

    let svg_path = dir.path().join("bad.svg");
    std::fs::write(&svg_path, bad_svg).unwrap();

    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();
    let data = RenderData::default();
    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &data,
        &[OutputFormat::Png],
        dir.path(),
        Some("bad-out"),
    )
    .unwrap();

    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "OVERLAPS_AVATAR_DESKTOP"),
        "expected OVERLAPS_AVATAR_DESKTOP warning, got: {:?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "EXCEEDS_SAFE_AREA"),
        "expected EXCEEDS_SAFE_AREA warning, got: {:?}",
        report.warnings
    );
}

#[test]
fn guides_overlay_is_embedded_when_requested() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let tpl = load_template("minimal-editorial").unwrap();
    let preset = get_preset("youtube-channel").unwrap();
    let dir = tempdir().unwrap();

    let data = RenderData {
        guides: true,
        ..RenderData::default()
    };

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &data,
        &[OutputFormat::Svg],
        dir.path(),
        Some("yt-guides"),
    )
    .unwrap();

    let svg = std::fs::read_to_string(&report.outputs[0]).unwrap();
    assert!(svg.contains("bannergen-guides"));
    assert!(svg.contains("SAFE AREA"));
}
