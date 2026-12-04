pub mod builtin;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::presets::{LayoutFamily, Rect};
use crate::templates::builtin::BUILTIN_TEMPLATES;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SlotKind {
    Text,
    Asset,
    Toggle,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlotSpec {
    pub id: String,
    pub kind: SlotKind,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub max_chars_hint: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TemplateManifest {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_view_box")]
    pub view_box: [f32; 4],
    #[serde(default)]
    pub content_box: Option<Rect>,
    #[serde(default)]
    pub supported_families: Vec<LayoutFamily>,
    #[serde(default)]
    pub slots: Vec<SlotSpec>,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

fn default_view_box() -> [f32; 4] {
    [0.0, 0.0, 1200.0, 360.0]
}

#[derive(Debug, Clone)]
pub struct LoadedTemplate {
    pub manifest: TemplateManifest,
    pub svg_source: String,
    pub base_dir: Option<PathBuf>,
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub slots: usize,
    pub supported_families: Vec<LayoutFamily>,
}

impl LoadedTemplate {
    pub fn summary(&self) -> TemplateSummary {
        TemplateSummary {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            description: self.manifest.description.clone(),
            builtin: self.builtin,
            slots: self.manifest.slots.len(),
            supported_families: self.manifest.supported_families.clone(),
        }
    }

    pub fn slot_defaults(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for slot in &self.manifest.slots {
            if let Some(default) = &slot.default {
                map.insert(slot.id.clone(), default.clone());
            }
        }
        map
    }
}

pub fn load_template(id_or_path: &str) -> Result<LoadedTemplate> {
    let candidate = Path::new(id_or_path);
    if candidate.exists() {
        return load_template_from_path(candidate);
    }

    let local_dir = Path::new("templates").join(id_or_path);
    if local_dir.is_dir() && local_dir.join("template.svg").exists() {
        return load_template_from_path(&local_dir);
    }

    if let Some(src) = BUILTIN_TEMPLATES.iter().find(|t| t.id == id_or_path) {
        let manifest: TemplateManifest = serde_json::from_str(src.manifest_json)
            .with_context(|| format!("Invalid built-in template manifest '{}'", src.id))?;
        return Ok(LoadedTemplate {
            manifest,
            svg_source: src.svg.to_string(),
            base_dir: None,
            builtin: true,
        });
    }

    bail!("Template '{id_or_path}' not found (checked path, ./templates/, and built-in templates)")
}

fn load_template_from_path(path: &Path) -> Result<LoadedTemplate> {
    if path.is_dir() {
        let manifest_path = path.join("template.json");
        let svg_path = path.join("template.svg");
        let svg_source = fs::read_to_string(&svg_path)
            .with_context(|| format!("Failed to read {}", svg_path.display()))?;

        let manifest = if manifest_path.exists() {
            let raw = fs::read_to_string(&manifest_path)
                .with_context(|| format!("Failed to read {}", manifest_path.display()))?;
            serde_json::from_str(&raw)
                .with_context(|| format!("Failed to parse {}", manifest_path.display()))?
        } else {
            let id = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("custom")
                .to_string();
            TemplateManifest {
                id: id.clone(),
                name: id,
                description: "Custom SVG template".into(),
                version: default_version(),
                view_box: default_view_box(),
                content_box: None,
                supported_families: vec![
                    LayoutFamily::Wide,
                    LayoutFamily::UltraWide,
                    LayoutFamily::CanvasCenter,
                ],
                slots: vec![],
            }
        };

        return Ok(LoadedTemplate {
            manifest,
            svg_source,
            base_dir: Some(path.to_path_buf()),
            builtin: false,
        });
    }

    if path.extension().and_then(|e| e.to_str()) == Some("svg") {
        let svg_source = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("custom")
            .to_string();
        let manifest = TemplateManifest {
            id: id.clone(),
            name: id,
            description: "Standalone SVG template".into(),
            version: default_version(),
            view_box: default_view_box(),
            content_box: None,
            supported_families: vec![
                LayoutFamily::Wide,
                LayoutFamily::UltraWide,
                LayoutFamily::CanvasCenter,
            ],
            slots: vec![],
        };
        return Ok(LoadedTemplate {
            manifest,
            svg_source,
            base_dir: path.parent().map(Path::to_path_buf),
            builtin: false,
        });
    }

    bail!(
        "Unsupported template path '{}': expected a template directory or .svg file",
        path.display()
    )
}

pub fn list_templates() -> Result<Vec<LoadedTemplate>> {
    let mut by_id: BTreeMap<String, LoadedTemplate> = BTreeMap::new();

    for src in BUILTIN_TEMPLATES {
        let manifest: TemplateManifest = serde_json::from_str(src.manifest_json)?;
        by_id.insert(
            manifest.id.clone(),
            LoadedTemplate {
                manifest,
                svg_source: src.svg.to_string(),
                base_dir: None,
                builtin: true,
            },
        );
    }

    let local_root = Path::new("templates");
    if local_root.is_dir()
        && let Ok(entries) = fs::read_dir(local_root)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && path.join("template.svg").exists()
                && let Ok(loaded) = load_template_from_path(&path)
                && !by_id.contains_key(&loaded.manifest.id)
            {
                by_id.insert(loaded.manifest.id.clone(), loaded);
            }
        }
    }

    Ok(by_id.into_values().collect())
}
