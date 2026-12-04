use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use rayon::prelude::*;
use schemars::schema_for;
use serde::Serialize;

use bannergen::brand::{BrandKit, LoadedBrand};
use bannergen::presets::{all_presets, get_preset};
use bannergen::profile::{LoadedProfile, ProfileConfig};
use bannergen::render::{OutputFormat, RenderReport, render_banner};
use bannergen::svg::compiler::RenderData;
use bannergen::templates::{TemplateManifest, list_templates, load_template};

#[derive(Parser, Debug)]
#[command(
    name = "bannergen",
    version,
    about = "Safe-zone-aware SVG social profile cover banner generator"
)]
struct Cli {
    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scaffold a starter brand.json, profile.json, and directories in the current workspace
    Init {
        /// Target directory (defaults to current working directory)
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// Overwrite existing starter files
        #[arg(long)]
        force: bool,
    },

    /// Print JSON Schema for brand, profile, or template manifests
    Schema {
        #[arg(value_enum)]
        target: SchemaTarget,
    },

    /// Brand kit operations
    Brand {
        #[command(subcommand)]
        action: BrandAction,
    },

    /// Social cover platform presets and safe-zone specs
    Presets {
        #[command(subcommand)]
        action: PresetsAction,
    },

    /// Built-in and local SVG templates
    Templates {
        #[command(subcommand)]
        action: TemplatesAction,
    },

    /// Render one or more cover banners from a brand kit and template
    Render {
        /// Path to brand.json or brand.yaml
        #[arg(long)]
        brand: PathBuf,

        /// Template ID (built-in or in ./templates/) or path to template directory/.svg
        #[arg(long, default_value = "personal-brand")]
        template: String,

        /// Comma-separated preset IDs (e.g. x-header,linkedin-personal,youtube-channel)
        #[arg(long, value_delimiter = ',', required = true)]
        preset: Vec<String>,

        /// Set text slot values as key=value (repeatable)
        #[arg(long = "set", value_parser = parse_key_val)]
        sets: Vec<(String, String)>,

        /// Set asset slot paths as key=path (repeatable)
        #[arg(long = "asset", value_parser = parse_key_path)]
        assets: Vec<(String, PathBuf)>,

        /// Optional avatar image to preview inside occlusion zone when --guides is enabled
        #[arg(long)]
        avatar: Option<PathBuf>,

        /// Overlay safe-area boundaries, responsive crops, and avatar occlusion zones
        #[arg(long)]
        guides: bool,

        /// Comma-separated output formats: png, svg, webp, jpg
        #[arg(long, value_delimiter = ',', default_value = "png")]
        format: Vec<String>,

        /// Output directory (resolved relative to current working directory)
        #[arg(long, default_value = "./dist")]
        out: PathBuf,

        /// Custom output file stem (only used when rendering a single preset)
        #[arg(long)]
        name: Option<String>,
    },

    /// Render a multi-platform cover pack from a profile.json/yaml in parallel
    Pack {
        /// Path to profile.json or profile.yaml
        profile: PathBuf,

        /// Override presets list (comma-separated)
        #[arg(long, value_delimiter = ',')]
        presets: Option<Vec<String>>,

        /// Override avatar image path for --guides preview
        #[arg(long)]
        avatar: Option<PathBuf>,

        /// Overlay safe-area boundaries and avatar occlusion zones
        #[arg(long)]
        guides: bool,

        /// Comma-separated output formats: png, svg, webp, jpg
        #[arg(long, value_delimiter = ',', default_value = "png")]
        format: Vec<String>,

        /// Output directory (resolved relative to current working directory)
        #[arg(long, default_value = "./dist")]
        out: PathBuf,
    },
}

#[derive(ValueEnum, Clone, Debug)]
enum SchemaTarget {
    Brand,
    Profile,
    Template,
}

#[derive(Subcommand, Debug)]
enum BrandAction {
    /// Validate a brand.json/yaml file (schema, files, and WCAG contrast)
    Validate { path: PathBuf },
}

#[derive(Subcommand, Debug)]
enum PresetsAction {
    /// List all supported social profile cover presets
    List,
    /// Inspect detailed geometry (safe area, viewports, avatar occlusions) of a preset
    Inspect { id: String },
}

#[derive(Subcommand, Debug)]
enum TemplatesAction {
    /// List all built-in and local templates
    List,
    /// Inspect manifest and slot definitions of a template
    Inspect { id: String },
}

fn parse_key_val(s: &str) -> std::result::Result<(String, String), String> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| format!("Expected KEY=VALUE, got '{s}'"))?;
    Ok((k.trim().to_string(), v.to_string()))
}

fn parse_key_path(s: &str) -> std::result::Result<(String, PathBuf), String> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| format!("Expected KEY=PATH, got '{s}'"))?;
    Ok((k.trim().to_string(), PathBuf::from(v.trim())))
}

fn parse_formats(raw: &[String]) -> Result<Vec<OutputFormat>> {
    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let fmt = OutputFormat::parse(item)?;
        if !out.contains(&fmt) {
            out.push(fmt);
        }
    }
    if out.is_empty() {
        out.push(OutputFormat::Png);
    }
    Ok(out)
}

#[derive(Serialize)]
struct InitReport {
    dir: PathBuf,
    created: Vec<PathBuf>,
    skipped: Vec<PathBuf>,
}

fn cmd_init(dir: &Path, force: bool, json: bool) -> Result<()> {
    fs::create_dir_all(dir)?;
    fs::create_dir_all(dir.join("assets"))?;
    fs::create_dir_all(dir.join("templates"))?;

    let mut created = Vec::new();
    let mut skipped = Vec::new();

    let starter_brand = serde_json::json!({
        "name": "My Brand",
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
            "heading": { "family": "Noto Sans", "weight": 700 },
            "body": { "family": "Noto Sans", "weight": 400 },
            "mono": { "family": "Fira Code", "weight": 400 }
        },
        "assets": {},
        "guidelines": {
            "minContrastRatio": 4.5,
            "tone": "Clear, concise, modern",
            "dos": ["Keep headline under 48 characters"],
            "donts": ["Never place text inside avatar occlusion zones"]
        }
    });

    let starter_profile = serde_json::json!({
        "brand": "./brand.json",
        "template": "personal-brand",
        "slots": {
            "badge": "OPEN SOURCE",
            "headline": "Building developer tools",
            "subheadline": "Rust · TypeScript · AI Agents",
            "handle": "@yourhandle · yoursite.dev"
        },
        "assets": {},
        "presets": ["x-header", "linkedin-personal", "youtube-channel", "github-profile"],
        "overrides": {}
    });

    for (filename, content) in [
        ("brand.json", serde_json::to_string_pretty(&starter_brand)?),
        (
            "profile.json",
            serde_json::to_string_pretty(&starter_profile)?,
        ),
    ] {
        let path = dir.join(filename);
        if path.exists() && !force {
            skipped.push(path);
        } else {
            fs::write(&path, format!("{content}\n"))?;
            created.push(path);
        }
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&InitReport {
                dir: dir.to_path_buf(),
                created,
                skipped,
            })?
        );
    } else {
        println!("Initialized bannergen workspace in {}", dir.display());
        for p in &created {
            println!("  created: {}", p.display());
        }
        for p in &skipped {
            println!("  skipped (exists): {}", p.display());
        }
        println!("\nNext step:\n  bannergen pack ./profile.json --guides --out ./dist");
    }

    Ok(())
}

fn print_render_reports(reports: &[RenderReport], json: bool) -> Result<()> {
    if json {
        if reports.len() == 1 {
            println!("{}", serde_json::to_string_pretty(&reports[0])?);
        } else {
            println!("{}", serde_json::to_string_pretty(reports)?);
        }
        return Ok(());
    }

    for r in reports {
        let outputs = r
            .outputs
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "✓ {:<18} {}x{}  [{}] -> {}",
            r.preset, r.width, r.height, r.template, outputs
        );
        for w in &r.warnings {
            println!("  ! [{}] {}", w.code, w.message);
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { dir, force } => cmd_init(&dir, force, cli.json)?,

        Commands::Schema { target } => {
            let schema = match target {
                SchemaTarget::Brand => serde_json::to_string_pretty(&schema_for!(BrandKit))?,
                SchemaTarget::Profile => {
                    serde_json::to_string_pretty(&schema_for!(ProfileConfig))?
                }
                SchemaTarget::Template => {
                    serde_json::to_string_pretty(&schema_for!(TemplateManifest))?
                }
            };
            println!("{schema}");
        }

        Commands::Brand { action } => match action {
            BrandAction::Validate { path } => {
                let brand = LoadedBrand::load(&path)?;
                let report = brand.validate();
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    if report.valid {
                        println!("✓ Brand kit '{}' is valid", brand.kit.name);
                    } else {
                        println!("✗ Brand kit '{}' has errors:", brand.kit.name);
                        for e in &report.errors {
                            println!("  error: {e}");
                        }
                    }
                    for w in &report.warnings {
                        println!("  warn: {w}");
                    }
                    println!("\nContrast checks:");
                    for c in &report.contrast_checks {
                        let mark = if c.passes { "✓" } else { "!" };
                        println!(
                            "  {mark} {:<26} {:.2}:1 (min {:.1}:1)",
                            c.pair, c.ratio, c.min_required
                        );
                    }
                }
                if !report.valid {
                    std::process::exit(1);
                }
            }
        },

        Commands::Presets { action } => match action {
            PresetsAction::List => {
                let presets = all_presets();
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&presets)?);
                } else {
                    println!(
                        "{:<20} {:<12} {:<10} {:<14} AVATAR ZONES",
                        "ID", "SIZE", "FAMILY", "SAFE AREA"
                    );
                    for p in presets {
                        let sa = p.safe_area;
                        println!(
                            "{:<20} {:<12} {:<10} {:<14} {}",
                            p.id,
                            format!("{}x{}", p.width, p.height),
                            format!("{:?}", p.layout_family),
                            format!("{:.0}x{:.0}", sa.width, sa.height),
                            p.avatar_occlusions.len()
                        );
                    }
                }
            }
            PresetsAction::Inspect { id } => {
                let preset = get_preset(&id)
                    .with_context(|| format!("Unknown preset '{id}'. Run `bannergen presets list`."))?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&preset)?);
                } else {
                    println!("{} ({})", preset.name, preset.id);
                    println!("  Platform: {}", preset.platform);
                    println!("  Canvas:   {}x{}", preset.width, preset.height);
                    println!(
                        "  SafeArea: x={:.0}, y={:.0}, w={:.0}, h={:.0}",
                        preset.safe_area.x,
                        preset.safe_area.y,
                        preset.safe_area.width,
                        preset.safe_area.height
                    );
                    if !preset.avatar_occlusions.is_empty() {
                        println!("  Avatar occlusions:");
                        for z in &preset.avatar_occlusions {
                            println!("    - {} [{}]: {:?}", z.label, z.device, z.shape);
                        }
                    }
                    if !preset.viewports.is_empty() {
                        println!("  Viewports:");
                        for v in &preset.viewports {
                            println!(
                                "    - {}: x={:.0}, y={:.0}, w={:.0}, h={:.0}",
                                v.label, v.rect.x, v.rect.y, v.rect.width, v.rect.height
                            );
                        }
                    }
                    println!("  Notes:    {}", preset.notes);
                }
            }
        },

        Commands::Templates { action } => match action {
            TemplatesAction::List => {
                let templates = list_templates()?;
                let summaries: Vec<_> = templates.iter().map(|t| t.summary()).collect();
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&summaries)?);
                } else {
                    println!(
                        "{:<20} {:<9} {:<6} DESCRIPTION",
                        "ID", "SOURCE", "SLOTS"
                    );
                    for s in summaries {
                        println!(
                            "{:<20} {:<9} {:<6} {}",
                            s.id,
                            if s.builtin { "builtin" } else { "local" },
                            s.slots,
                            s.description
                        );
                    }
                }
            }
            TemplatesAction::Inspect { id } => {
                let tpl = load_template(&id)?;
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&tpl.manifest)?);
                } else {
                    println!("{} ({})", tpl.manifest.name, tpl.manifest.id);
                    println!("  {}\n", tpl.manifest.description);
                    println!("  Slots:");
                    for slot in &tpl.manifest.slots {
                        let req = if slot.required { "required" } else { "optional" };
                        println!(
                            "    - {:<14} [{:?}, {}] {}",
                            slot.id, slot.kind, req, slot.description
                        );
                    }
                }
            }
        },

        Commands::Render {
            brand,
            template,
            preset,
            sets,
            assets,
            avatar,
            guides,
            format,
            out,
            name,
        } => {
            let loaded_brand = LoadedBrand::load(&brand)?;
            let loaded_template = load_template(&template)?;
            let formats = parse_formats(&format)?;

            let mut slot_map = BTreeMap::new();
            for (k, v) in sets {
                slot_map.insert(k, v);
            }
            let mut asset_map = BTreeMap::new();
            for (k, p) in assets {
                asset_map.insert(k, p);
            }

            let data = RenderData {
                slots: slot_map,
                assets: asset_map,
                guides,
                avatar,
            };

            let presets: Vec<_> = preset
                .iter()
                .map(|id| {
                    get_preset(id)
                        .with_context(|| format!("Unknown preset '{id}'. Run `bannergen presets list`."))
                })
                .collect::<Result<Vec<_>>>()?;

            let single_name = if presets.len() == 1 {
                name.as_deref()
            } else {
                None
            };

            let reports: Vec<RenderReport> = presets
                .par_iter()
                .map(|p| {
                    render_banner(
                        &loaded_brand,
                        &loaded_template,
                        p,
                        &data,
                        &formats,
                        &out,
                        single_name,
                    )
                })
                .collect::<Result<Vec<_>>>()?;

            print_render_reports(&reports, cli.json)?;
        }

        Commands::Pack {
            profile,
            presets,
            avatar,
            guides,
            format,
            out,
        } => {
            let loaded_profile = LoadedProfile::load(&profile)?;
            let brand_path = loaded_profile.resolve_path(&loaded_profile.config.brand);
            let loaded_brand = LoadedBrand::load(&brand_path)?;
            let formats = parse_formats(&format)?;

            let preset_ids = presets.unwrap_or_else(|| {
                if loaded_profile.config.presets.is_empty() {
                    vec![
                        "x-header".into(),
                        "linkedin-personal".into(),
                        "youtube-channel".into(),
                        "github-profile".into(),
                    ]
                } else {
                    loaded_profile.config.presets.clone()
                }
            });

            if preset_ids.is_empty() {
                bail!("No presets specified in profile or --presets flag");
            }

            let default_avatar = avatar.or_else(|| {
                loaded_profile
                    .config
                    .avatar
                    .as_ref()
                    .map(|p| loaded_profile.resolve_path(p))
            });

            let resolved_presets: Vec<_> = preset_ids
                .iter()
                .map(|id| {
                    get_preset(id)
                        .with_context(|| format!("Unknown preset '{id}'. Run `bannergen presets list`."))
                })
                .collect::<Result<Vec<_>>>()?;

            let reports: Vec<RenderReport> = resolved_presets
                .par_iter()
                .map(|p| {
                    let ov = loaded_profile.config.overrides.get(&p.id);
                    let tpl_id = ov
                        .and_then(|o| o.template.as_deref())
                        .unwrap_or(&loaded_profile.config.template);
                    let tpl = load_template(tpl_id)?;

                    let mut slots = loaded_profile.config.slots.clone();
                    if let Some(o) = ov {
                        for (k, v) in &o.slots {
                            slots.insert(k.clone(), v.clone());
                        }
                    }

                    let mut assets: BTreeMap<String, PathBuf> = loaded_profile
                        .config
                        .assets
                        .iter()
                        .map(|(k, v)| (k.clone(), loaded_profile.resolve_path(v)))
                        .collect();
                    if let Some(o) = ov {
                        for (k, v) in &o.assets {
                            assets.insert(k.clone(), loaded_profile.resolve_path(v));
                        }
                    }

                    let data = RenderData {
                        slots,
                        assets,
                        guides,
                        avatar: default_avatar.clone(),
                    };

                    render_banner(&loaded_brand, &tpl, p, &data, &formats, &out, None)
                })
                .collect::<Result<Vec<_>>>()?;

            print_render_reports(&reports, cli.json)?;
        }
    }

    Ok(())
}
