use std::collections::BTreeMap;
use std::path::Path;

use bannergen::brand::LoadedBrand;
use bannergen::presets::{all_presets, get_preset};
use bannergen::render::sheet::{ContactSheetItem, generate_contact_sheet};
use bannergen::render::{OutputFormat, render_banner, render_banner_with_preview};
use bannergen::svg::compiler::RenderData;
use bannergen::templates::{list_templates, load_template};
use tempfile::tempdir;

#[test]
fn all_presets_have_safe_area_within_canvas() {
    for preset in all_presets() {
        let sa = preset.safe_area;
        assert!(
            sa.x >= 0.0 && sa.y >= 0.0,
            "negative safe_area on {}",
            preset.id
        );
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
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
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
            ..RenderData::default()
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
        ..RenderData::default()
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

#[test]
fn brand_theme_overrides_colors_and_assets() {
    let base = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let light = base.with_theme(Some("light")).unwrap();

    assert_eq!(light.active_theme.as_deref(), Some("light"));
    assert_eq!(light.kit.colors.background, "#F8FAFC");
    assert_eq!(light.kit.colors.text, "#0F172A");
    assert!(
        light
            .resolve_asset("logoLight")
            .unwrap()
            .ends_with("logo-dark.svg")
    );

    let report = light.validate();
    assert!(report.valid, "light theme errors: {:?}", report.errors);
    assert!(base.with_theme(Some("nonexistent")).is_err());
}

#[test]
fn contact_sheet_renders_valid_png() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let tpl = load_template("personal-brand").unwrap();
    let dir = tempdir().unwrap();

    let mut items = Vec::new();
    for id in ["x-header", "github-profile"] {
        let preset = get_preset(id).unwrap();
        let (report, png) = render_banner_with_preview(
            &brand,
            &tpl,
            &preset,
            &RenderData {
                offline: true,
                ..RenderData::default()
            },
            &[OutputFormat::Png],
            dir.path(),
            None,
            true,
        )
        .unwrap();
        items.push(ContactSheetItem {
            report,
            png_bytes: png.unwrap(),
        });
    }

    let sheet_path = dir.path().join("contact-sheet.png");
    generate_contact_sheet(&brand.kit.name, &items, false, &sheet_path).unwrap();
    let (w, h) = image::image_dimensions(&sheet_path).unwrap();
    assert_eq!(w, 1600);
    assert!(h > 600);
}

#[test]
fn offline_google_font_degrades_gracefully_with_warning() {
    let dir = tempdir().unwrap();
    let brand_path = dir.path().join("brand.json");
    std::fs::write(
        &brand_path,
        r##"{
          "name": "Offline Test",
          "colors": {
            "primary": "#0F172A",
            "secondary": "#1E293B",
            "accent": "#38BDF8",
            "background": "#020617",
            "surface": "#0F172A",
            "text": "#F8FAFC",
            "textMuted": "#94A3B8"
          },
          "typography": {
            "heading": { "family": "Uncached Fantasy Font XYZ", "weight": 700, "google": true },
            "body": { "family": "Noto Sans", "weight": 400 }
          }
        }"##,
    )
    .unwrap();

    let brand = LoadedBrand::load(&brand_path).unwrap();
    let tpl = load_template("minimal-editorial").unwrap();
    let preset = get_preset("github-profile").unwrap();

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &RenderData {
            offline: true,
            ..RenderData::default()
        },
        &[OutputFormat::Svg],
        dir.path(),
        Some("offline-test"),
    )
    .unwrap();

    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "FONT_RESOLVE_WARNING"),
        "expected FONT_RESOLVE_WARNING, got: {:?}",
        report.warnings
    );
}

#[test]
fn filter_brand_color_tokens_resolve_in_defs_and_themes() {
    let base = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let light = base.with_theme(Some("light")).unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <defs>
        <filter id="glow" x="-20%" y="-20%" width="140%" height="140%">
          <feDropShadow dx="0" dy="4" stdDeviation="6" data-brand-flood-color="accent" flood-color="#000000" flood-opacity="0.7" />
        </filter>
        <filter id="lit">
          <feDiffuseLighting surfaceScale="2" data-brand-lighting-color="primary" lighting-color="#ffffff">
            <feDistantLight azimuth="45" elevation="55" />
          </feDiffuseLighting>
        </filter>
      </defs>
      <g data-region="background">
        <rect x="0" y="0" width="1200" height="360" data-brand-fill="background" fill="#000" />
      </g>
      <g data-region="content">
        <rect x="100" y="80" width="400" height="120" rx="12" filter="url(#glow)" data-brand-fill="surface" fill="#111" />
      </g>
    </svg>"##;

    let svg_path = dir.path().join("filters.svg");
    std::fs::write(&svg_path, svg).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();

    let report = render_banner(
        &light,
        &tpl,
        &preset,
        &RenderData::default(),
        &[OutputFormat::Svg, OutputFormat::Png],
        dir.path(),
        Some("filters-light"),
    )
    .unwrap();

    let compiled = std::fs::read_to_string(&report.outputs[0]).unwrap();
    assert!(compiled.contains(&format!("flood-color=\"{}\"", light.kit.colors.accent)));
    assert!(compiled.contains(&format!("lighting-color=\"{}\"", light.kit.colors.primary)));
    assert!(!compiled.contains("data-brand-flood-color"));
    assert!(!compiled.contains("data-brand-lighting-color"));
}

#[test]
fn typography_display_italic_text_transform_and_letter_spacing_work() {
    let dir = tempdir().unwrap();
    let brand_path = dir.path().join("brand.json");
    std::fs::write(
        &brand_path,
        r##"{
          "name": "Editorial Test",
          "colors": {
            "primary": "#0F172A",
            "secondary": "#1E293B",
            "accent": "#F43F5E",
            "background": "#020617",
            "surface": "#0F172A",
            "text": "#F8FAFC",
            "textMuted": "#94A3B8"
          },
          "typography": {
            "display": { "family": "Noto Sans", "weight": 700, "style": "italic" },
            "heading": { "family": "Noto Sans", "weight": 700 },
            "body": { "family": "Noto Sans", "weight": 400 }
          }
        }"##,
    )
    .unwrap();

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <g data-region="background">
        <rect x="0" y="0" width="1200" height="360" data-brand-fill="background" fill="#020617" />
      </g>
      <g data-region="content">
        <text x="60" y="120" font-size="64" letter-spacing="10"
          data-slot="headline" data-font="display" data-text-transform="uppercase"
          data-max-width="520" data-max-lines="1" data-fit="shrink" data-min-size="16"
          data-brand-fill="text" fill="#F8FAFC">future synth wave</text>
        <text x="60" y="210" font-size="24" font-style="italic"
          data-slot="subheadline" data-font="body" data-text-transform="capitalize"
          data-max-width="700" data-max-lines="1"
          data-brand-fill="textMuted" fill="#94A3B8">design systems for everyone</text>
      </g>
    </svg>"##;

    let svg_path = dir.path().join("typo.svg");
    std::fs::write(&svg_path, svg).unwrap();

    let brand = LoadedBrand::load(&brand_path).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();
    let preset = get_preset("x-header").unwrap();

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &RenderData::default(),
        &[OutputFormat::Svg, OutputFormat::Png],
        dir.path(),
        Some("typo-out"),
    )
    .unwrap();

    let compiled = std::fs::read_to_string(&report.outputs[0]).unwrap();
    assert!(compiled.contains("FUTURE SYNTH WAVE"));
    assert!(compiled.contains("Design Systems For Everyone"));
    assert!(compiled.contains("font-style=\"italic\""));
    assert!(!compiled.contains("data-text-transform"));

    // Wide letter-spacing (10px) on a 520px max-width must shrink the 64px headline
    assert!(
        !compiled.contains("font-size=\"64.0\""),
        "expected headline with letter-spacing=10 to shrink below 64px, got:\n{compiled}"
    );
    assert!(
        report.warnings.is_empty(),
        "unexpected warnings: {:?}",
        report.warnings
    );
}

#[test]
fn background_asset_slots_do_not_trigger_safe_area_or_avatar_warnings() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    // Generate a 1500x500 PNG texture
    let tex_path = dir.path().join("bg-texture.png");
    let img = image::RgbaImage::from_pixel(1500, 500, image::Rgba([20, 30, 50, 255]));
    img.save(&tex_path).unwrap();

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <g data-region="background">
        <image x="0" y="0" width="1200" height="360" data-asset-slot="bg" data-fit="cover" />
      </g>
      <g data-region="content">
        <text x="80" y="180" font-size="48" data-slot="headline" data-font="heading"
          data-max-width="900" data-max-lines="1" data-brand-fill="text" fill="#F8FAFC">Clean Foreground</text>
      </g>
    </svg>"##;

    let svg_path = dir.path().join("bg-asset.svg");
    std::fs::write(&svg_path, svg).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();

    let data = RenderData {
        assets: BTreeMap::from([("bg".into(), tex_path)]),
        ..RenderData::default()
    };

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &data,
        &[OutputFormat::Png, OutputFormat::Svg],
        dir.path(),
        Some("bg-asset-out"),
    )
    .unwrap();

    assert!(
        report.warnings.is_empty(),
        "background asset must not emit safe-area or avatar warnings, got: {:?}",
        report.warnings
    );
}
