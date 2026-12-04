use std::collections::BTreeMap;
use std::path::Path;

use bannergen::brand::LoadedBrand;
use bannergen::presets::{all_presets, get_preset};
use bannergen::render::sheet::{generate_contact_sheet, generate_contact_sheet_with_options};
use bannergen::render::{
    OutputFormat, RenderOptions, render_banner, render_banner_with_options,
};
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
        let (_report, item) = render_banner_with_options(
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
            RenderOptions::default(),
            true,
        )
        .unwrap();
        let item = item.unwrap();
        assert!(
            item.compiled_svg.is_some(),
            "contact sheet item should carry vector SVG for direct sharp rendering"
        );
        items.push(item);
    }

    let sheet_path = dir.path().join("contact-sheet.png");
    generate_contact_sheet(&brand.kit.name, &items, false, &sheet_path).unwrap();
    let (w, h) = image::image_dimensions(&sheet_path).unwrap();
    assert_eq!(w, 1600);
    assert!(h > 600);

    // Also verify @2x HiDPI contact sheet rendering
    let sheet_2x_path = dir.path().join("contact-sheet-2x.png");
    generate_contact_sheet_with_options(
        &brand.kit.name,
        &items,
        false,
        &sheet_2x_path,
        RenderOptions {
            scale: 2.0,
            supersample: Some(1),
            dither: true,
        },
    )
    .unwrap();
    let (w2, h2) = image::image_dimensions(&sheet_2x_path).unwrap();
    assert_eq!(w2, 3200);
    assert_eq!(h2, h * 2);

    // 4+ presets switch to compact 2-column grid so height stays vision-friendly
    for id in ["linkedin-personal", "youtube-channel"] {
        let preset = get_preset(id).unwrap();
        let (_report, item) = render_banner_with_options(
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
            RenderOptions {
                scale: 1.0,
                supersample: Some(1),
                dither: false,
            },
            true,
        )
        .unwrap();
        items.push(item.unwrap());
    }
    let grid_path = dir.path().join("contact-sheet-4.jpg");
    generate_contact_sheet(&brand.kit.name, &items, false, &grid_path).unwrap();
    let (gw, gh) = image::image_dimensions(&grid_path).unwrap();
    assert_eq!(gw, 1600);
    assert!(
        gh < 1200,
        "4-preset 2-column contact sheet should stay compact (<1200px tall), got {gw}x{gh}"
    );
    let jpg_bytes = std::fs::read(&grid_path).unwrap();
    assert_eq!(
        &jpg_bytes[0..3],
        &[0xFF, 0xD8, 0xFF],
        "expected JPEG header for .jpg contact sheet"
    );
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

#[test]
fn backdrop_blur_blurs_background_strictly_inside_glass_card() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let dir = tempdir().unwrap();

    // Sharp blue/red vertical split at x=600 in background, glass card centered across x=600 in content
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <g data-region="background">
        <rect x="0" y="0" width="600" height="360" fill="#0022FF" />
        <rect x="600" y="0" width="600" height="360" fill="#FF2200" />
      </g>
      <g data-region="content">
        <rect
          x="300" y="60" width="600" height="240" rx="24"
          data-backdrop-blur="20"
          data-backdrop-saturate="1.15"
          data-noise="0.04"
          fill="#FFFFFF" fill-opacity="0.10"
          stroke="#FFFFFF" stroke-opacity="0.35" stroke-width="1.5"
        />
        <text x="600" y="190" text-anchor="middle" font-size="40"
          data-slot="headline" data-font="heading"
          data-max-width="520" data-max-lines="1"
          data-brand-fill="text" fill="#FFFFFF">Frosted Glass</text>
      </g>
    </svg>"##;

    let svg_path = dir.path().join("glass.svg");
    std::fs::write(&svg_path, svg).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();

    for preset_id in ["x-header", "youtube-channel"] {
        let preset = get_preset(preset_id).unwrap();
        let report = render_banner(
            &brand,
            &tpl,
            &preset,
            &RenderData::default(),
            &[OutputFormat::Png, OutputFormat::Svg],
            dir.path(),
            Some(preset_id),
        )
        .unwrap();

        assert!(
            report.warnings.is_empty(),
            "unexpected warnings on {preset_id}: {:?}",
            report.warnings
        );

        let compiled = std::fs::read_to_string(&report.outputs[1]).unwrap();
        assert!(compiled.contains("bannergen-backdrop-clip-1"));
        assert!(compiled.contains("data:image/png;base64,"));
        assert!(!compiled.contains("data-backdrop-blur"));
        assert!(!compiled.contains("__bannergen_"));

        let png = image::open(&report.outputs[0]).unwrap().to_rgba8();
        let cx = preset.width / 2;

        // Outside the card (near top edge y=10), the blue/red split must stay sharp
        let top_left = png.get_pixel(cx - 8, 10);
        let top_right = png.get_pixel(cx + 8, 10);
        assert!(
            top_left[2] > 200 && top_left[0] < 30,
            "{preset_id} top_left should be pure blue: {:?}",
            top_left
        );
        assert!(
            top_right[0] > 200 && top_right[2] < 30,
            "{preset_id} top_right should be pure red: {:?}",
            top_right
        );

        // Inside the glass card right along the split (below headline, e.g. 58% of height),
        // the blue & red halves must be blended together by the backdrop blur
        let sa = preset.safe_area;
        let sample_y = (sa.y + sa.height * 0.72) as u32;
        let inside_mid = png.get_pixel(cx, sample_y);
        assert!(
            inside_mid[0] > 70 && inside_mid[2] > 70,
            "{preset_id} center inside glass card should blend red & blue: {:?}",
            inside_mid
        );
    }
}

#[test]
fn noise_overlay_produces_grain_on_flat_background_and_standalone_shapes() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let preset = get_preset("github-profile").unwrap();
    let dir = tempdir().unwrap();

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <g data-region="background">
        <rect x="0" y="0" width="1200" height="360" fill="#1E293B" data-noise="0.20" data-noise-frequency="0.8" data-noise-seed="7" />
      </g>
      <g data-region="content">
        <rect x="80" y="60" width="400" height="200" rx="20" data-noise="0.12" />
      </g>
    </svg>"##;

    let svg_path = dir.path().join("noise.svg");
    std::fs::write(&svg_path, svg).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &RenderData::default(),
        &[OutputFormat::Png, OutputFormat::Svg],
        dir.path(),
        Some("noise-out"),
    )
    .unwrap();

    let compiled = std::fs::read_to_string(&report.outputs[1]).unwrap();
    assert!(compiled.contains("bannergen-noise-1"));
    assert!(compiled.contains("bannergen-noise-2"));
    assert!(compiled.contains("feTurbulence"));
    assert!(!compiled.contains("data-noise"));

    // Verify pixels across the flat background actually have grain variance
    let png = image::open(&report.outputs[0]).unwrap().to_rgba8();
    let mut distinct_reds = std::collections::BTreeSet::new();
    for x in 900..1000 {
        distinct_reds.insert(png.get_pixel(x, 100)[0]);
    }
    assert!(
        distinct_reds.len() > 8,
        "expected procedural grain variance across flat background, got {} distinct values",
        distinct_reds.len()
    );
}

#[test]
fn hidpi_scale_2x_outputs_double_dimensions_with_192_dpi_phys_chunk() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let tpl = load_template("personal-brand").unwrap();
    let preset = get_preset("discord-profile").unwrap(); // 600x240 -> 1200x480 at @2x
    let dir = tempdir().unwrap();

    let opts = RenderOptions {
        scale: 2.0,
        supersample: None,
        dither: true,
    };

    let (report, _) = render_banner_with_options(
        &brand,
        &tpl,
        &preset,
        &RenderData {
            offline: true,
            ..RenderData::default()
        },
        &[OutputFormat::Png, OutputFormat::Jpg],
        dir.path(),
        Some("discord-2x"),
        opts,
        false,
    )
    .unwrap();

    assert_eq!(report.width, 1200);
    assert_eq!(report.height, 480);
    assert!((report.scale - 2.0).abs() < 1e-5);

    let png_path = dir.path().join("discord-2x.png");
    let (w, h) = image::image_dimensions(&png_path).unwrap();
    assert_eq!((w, h), (1200, 480));

    // Verify 192 DPI (7559 px/m) pHYs metadata chunk
    let bytes = std::fs::read(&png_path).unwrap();
    assert_eq!(&bytes[37..41], b"pHYs");
    let ppm = u32::from_be_bytes(bytes[41..45].try_into().unwrap());
    assert_eq!(ppm, 7559);
}

#[test]
fn large_raster_asset_is_pre_downsampled_without_false_low_res_warning() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let tpl = load_template("personal-brand").unwrap();
    let preset = get_preset("discord-profile").unwrap();
    let dir = tempdir().unwrap();

    // Create a large 2400x2400 raster photo for the 248x248 photo slot
    let photo_path = dir.path().join("huge-photo.png");
    let mut img = image::RgbaImage::new(2400, 2400);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let v = (((x / 32) + (y / 32)) % 2 * 180 + 40) as u8;
        *px = image::Rgba([v, 120, 220, 255]);
    }
    img.save(&photo_path).unwrap();

    let data = RenderData {
        assets: BTreeMap::from([("photo".into(), photo_path)]),
        offline: true,
        ..RenderData::default()
    };

    let report = render_banner(
        &brand,
        &tpl,
        &preset,
        &data,
        &[OutputFormat::Svg, OutputFormat::Png],
        dir.path(),
        Some("photo-downsampled"),
    )
    .unwrap();

    assert!(
        !report.warnings.iter().any(|w| w.code == "LOW_RES_ASSET"),
        "2400x2400 photo must not trigger LOW_RES_ASSET: {:?}",
        report.warnings
    );

    // Extract embedded base64 PNG from compiled SVG and confirm it was pre-downsampled below 2400px
    let compiled_svg = std::fs::read_to_string(dir.path().join("photo-downsampled.svg")).unwrap();
    let marker = "data:image/png;base64,";
    let start = compiled_svg.find(marker).expect("embedded PNG data URI") + marker.len();
    let end = compiled_svg[start..].find('"').unwrap() + start;
    use base64::Engine;
    let decoded_png = base64::engine::general_purpose::STANDARD
        .decode(&compiled_svg[start..end])
        .unwrap();
    let embedded = image::load_from_memory(&decoded_png).unwrap();
    assert!(
        embedded.width() < 1000 && embedded.height() < 1000,
        "expected pre-downsampled asset (<1000px), got {}x{}",
        embedded.width(),
        embedded.height()
    );
}

#[test]
fn geometry_inspector_catches_slot_to_slot_overlap() {
    let brand = LoadedBrand::load(Path::new("examples/brand.json")).unwrap();
    let preset = get_preset("x-header").unwrap();
    let dir = tempdir().unwrap();

    // Two foreground text slots placed at the exact same y coordinate so they overlap
    let overlapping_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360">
      <g data-region="background">
        <rect x="0" y="0" width="1200" height="360" data-brand-fill="background" fill="#020617" />
      </g>
      <g data-region="content">
        <text x="60" y="160" font-size="56" data-slot="headline" data-font="heading"
          data-max-width="700" data-max-lines="1" data-brand-fill="text" fill="#F8FAFC">Colliding Headline</text>
        <text x="80" y="160" font-size="28" data-slot="subheadline" data-font="body"
          data-max-width="700" data-max-lines="1" data-brand-fill="textMuted" fill="#94A3B8">Overlapping Subheadline</text>
      </g>
    </svg>"##;

    let svg_path = dir.path().join("overlap.svg");
    std::fs::write(&svg_path, overlapping_svg).unwrap();
    let tpl = load_template(svg_path.to_str().unwrap()).unwrap();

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
        Some("overlap-out"),
    )
    .unwrap();

    assert!(
        report.warnings.iter().any(|w| w.code == "SLOT_OVERLAP"),
        "expected SLOT_OVERLAP warning, got: {:?}",
        report.warnings
    );
}
