pub mod contrast;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::brand::contrast::{ContrastCheck, contrast_ratio, parse_css_color};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BrandKit {
    pub name: String,
    pub colors: BrandColors,
    #[serde(default)]
    pub typography: BrandTypography,
    #[serde(default)]
    pub assets: BTreeMap<String, PathBuf>,
    #[serde(default)]
    pub themes: BTreeMap<String, BrandThemeOverride>,
    #[serde(default)]
    pub guidelines: Option<BrandGuidelines>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandColorOverrides {
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub secondary: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub surface: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_muted: Option<String>,
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandThemeOverride {
    #[serde(default)]
    pub colors: BrandColorOverrides,
    #[serde(default)]
    pub assets: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandColors {
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub background: String,
    pub surface: String,
    pub text: String,
    pub text_muted: String,
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

impl BrandColors {
    pub fn resolve(&self, key: &str) -> Option<&str> {
        match key {
            "primary" => Some(&self.primary),
            "secondary" => Some(&self.secondary),
            "accent" => Some(&self.accent),
            "background" => Some(&self.background),
            "surface" => Some(&self.surface),
            "text" => Some(&self.text),
            "textMuted" | "text_muted" => Some(&self.text_muted),
            other => self.extra.get(other).map(String::as_str),
        }
    }

    pub fn all_entries(&self) -> Vec<(&str, &str)> {
        let mut out = vec![
            ("primary", self.primary.as_str()),
            ("secondary", self.secondary.as_str()),
            ("accent", self.accent.as_str()),
            ("background", self.background.as_str()),
            ("surface", self.surface.as_str()),
            ("text", self.text.as_str()),
            ("textMuted", self.text_muted.as_str()),
        ];
        for (k, v) in &self.extra {
            out.push((k.as_str(), v.as_str()));
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BrandTypography {
    #[serde(default)]
    pub display: Option<FontSpec>,
    #[serde(default = "default_heading_font")]
    pub heading: FontSpec,
    #[serde(default = "default_body_font")]
    pub body: FontSpec,
    #[serde(default = "default_mono_font")]
    pub mono: Option<FontSpec>,
}

impl Default for BrandTypography {
    fn default() -> Self {
        Self {
            display: None,
            heading: default_heading_font(),
            body: default_body_font(),
            mono: default_mono_font(),
        }
    }
}

fn default_heading_font() -> FontSpec {
    FontSpec {
        family: "Noto Sans".to_string(),
        file: None,
        weight: Some(700),
        style: FontStyle::Normal,
        google: false,
    }
}

fn default_body_font() -> FontSpec {
    FontSpec {
        family: "Noto Sans".to_string(),
        file: None,
        weight: Some(400),
        style: FontStyle::Normal,
        google: false,
    }
}

fn default_mono_font() -> Option<FontSpec> {
    Some(FontSpec {
        family: "Fira Code".to_string(),
        file: None,
        weight: Some(400),
        style: FontStyle::Normal,
        google: false,
    })
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

impl FontStyle {
    pub fn as_svg_attr(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Italic => "italic",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FontSpec {
    pub family: String,
    #[serde(default)]
    pub file: Option<PathBuf>,
    #[serde(default)]
    pub weight: Option<u16>,
    #[serde(default)]
    pub style: FontStyle,
    /// When true and no local `file` is set, auto-download & cache the TTF from Google Fonts
    #[serde(default)]
    pub google: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandGuidelines {
    #[serde(default)]
    pub min_contrast_ratio: Option<f64>,
    #[serde(default)]
    pub logo_min_clearspace_ratio: Option<f64>,
    #[serde(default)]
    pub tone: Option<String>,
    #[serde(default)]
    pub dos: Vec<String>,
    #[serde(default)]
    pub donts: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct LoadedBrand {
    pub kit: BrandKit,
    pub base_dir: PathBuf,
    pub source_path: PathBuf,
    pub active_theme: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct BrandValidationReport {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub contrast_checks: Vec<ContrastCheck>,
}

impl LoadedBrand {
    pub fn load(path: &Path) -> Result<Self> {
        let canonical = path.to_path_buf();
        let raw = fs::read_to_string(&canonical)
            .with_context(|| format!("Failed to read brand kit file: {}", canonical.display()))?;

        let ext = canonical
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let kit: BrandKit = match ext.as_str() {
            "yaml" | "yml" => serde_yaml::from_str(&raw).with_context(|| {
                format!("Failed to parse YAML brand kit: {}", canonical.display())
            })?,
            _ => serde_json::from_str(&raw).with_context(|| {
                format!("Failed to parse JSON brand kit: {}", canonical.display())
            })?,
        };

        let base_dir = canonical
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        Ok(Self {
            kit,
            base_dir,
            source_path: canonical,
            active_theme: None,
        })
    }

    pub fn with_theme(&self, theme: Option<&str>) -> Result<Self> {
        let Some(name) = theme else {
            return Ok(self.clone());
        };
        let Some(override_spec) = self.kit.themes.get(name) else {
            let available = if self.kit.themes.is_empty() {
                "none defined".to_string()
            } else {
                self.kit
                    .themes
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            bail!(
                "Theme '{name}' not found in brand kit '{}' (available: {available})",
                self.kit.name
            );
        };

        let mut merged = self.clone();
        merged.active_theme = Some(name.to_string());

        let c = &override_spec.colors;
        if let Some(v) = &c.primary {
            merged.kit.colors.primary = v.clone();
        }
        if let Some(v) = &c.secondary {
            merged.kit.colors.secondary = v.clone();
        }
        if let Some(v) = &c.accent {
            merged.kit.colors.accent = v.clone();
        }
        if let Some(v) = &c.background {
            merged.kit.colors.background = v.clone();
        }
        if let Some(v) = &c.surface {
            merged.kit.colors.surface = v.clone();
        }
        if let Some(v) = &c.text {
            merged.kit.colors.text = v.clone();
        }
        if let Some(v) = &c.text_muted {
            merged.kit.colors.text_muted = v.clone();
        }
        for (k, v) in &c.extra {
            merged.kit.colors.extra.insert(k.clone(), v.clone());
        }
        for (k, v) in &override_spec.assets {
            merged.kit.assets.insert(k.clone(), v.clone());
        }

        Ok(merged)
    }

    pub fn resolve_path(&self, rel_or_abs: &Path) -> PathBuf {
        if rel_or_abs.is_absolute() {
            rel_or_abs.to_path_buf()
        } else {
            self.base_dir.join(rel_or_abs)
        }
    }

    pub fn resolve_color(&self, token: &str) -> String {
        if let Some(found) = self.kit.colors.resolve(token) {
            found.to_string()
        } else {
            token.to_string()
        }
    }

    pub fn resolve_asset(&self, key: &str) -> Option<PathBuf> {
        self.kit
            .assets
            .get(key)
            .or_else(|| {
                if key == "logo" {
                    self.kit.assets.get("logoLight")
                } else {
                    None
                }
            })
            .map(|p| self.resolve_path(p))
    }

    pub fn typography_roles(&self) -> [(&'static str, Option<&FontSpec>); 4] {
        [
            ("display", self.kit.typography.display.as_ref()),
            ("heading", Some(&self.kit.typography.heading)),
            ("body", Some(&self.kit.typography.body)),
            ("mono", self.kit.typography.mono.as_ref()),
        ]
    }

    pub fn font_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for (_, spec) in self.typography_roles() {
            if let Some(spec) = spec
                && let Some(file) = &spec.file
            {
                files.push(self.resolve_path(file));
            }
        }
        files
    }

    pub fn font_for_role(&self, role: &str) -> &FontSpec {
        match role {
            "display" => self
                .kit
                .typography
                .display
                .as_ref()
                .unwrap_or(&self.kit.typography.heading),
            "heading" => &self.kit.typography.heading,
            "mono" => self
                .kit
                .typography
                .mono
                .as_ref()
                .unwrap_or(&self.kit.typography.body),
            _ => &self.kit.typography.body,
        }
    }

    pub fn validate(&self) -> BrandValidationReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let mut contrast_checks = Vec::new();

        for (key, value) in self.kit.colors.all_entries() {
            if let Err(err) = parse_css_color(value) {
                errors.push(format!("Color '{key}' is invalid: {err}"));
            }
        }

        for (role, spec) in self.typography_roles() {
            if let Some(spec) = spec
                && let Some(file) = &spec.file
            {
                let resolved = self.resolve_path(file);
                if !resolved.exists() {
                    errors.push(format!(
                        "Font file for '{role}' not found: {}",
                        resolved.display()
                    ));
                }
            }
        }

        for (asset_key, rel_path) in &self.kit.assets {
            let resolved = self.resolve_path(rel_path);
            if !resolved.exists() {
                errors.push(format!(
                    "Brand asset '{asset_key}' not found: {}",
                    resolved.display()
                ));
            }
        }

        let min_ratio = self
            .kit
            .guidelines
            .as_ref()
            .and_then(|g| g.min_contrast_ratio)
            .unwrap_or(4.5);

        let pairs = [
            (
                "text on background",
                &self.kit.colors.text,
                &self.kit.colors.background,
                min_ratio,
            ),
            (
                "text on surface",
                &self.kit.colors.text,
                &self.kit.colors.surface,
                min_ratio,
            ),
            (
                "textMuted on background",
                &self.kit.colors.text_muted,
                &self.kit.colors.background,
                3.0,
            ),
            (
                "accent on background",
                &self.kit.colors.accent,
                &self.kit.colors.background,
                3.0,
            ),
        ];

        for (label, fg, bg, req) in pairs {
            if let Ok(ratio) = contrast_ratio(fg, bg) {
                let passes = ratio >= req;
                if !passes {
                    warnings.push(format!(
                        "Low contrast for {label} ({fg} on {bg}): {ratio:.2}:1 < {req:.1}:1"
                    ));
                }
                contrast_checks.push(ContrastCheck {
                    pair: label.to_string(),
                    foreground: fg.clone(),
                    background: bg.clone(),
                    ratio,
                    min_required: req,
                    passes,
                });
            }
        }

        BrandValidationReport {
            valid: errors.is_empty(),
            errors,
            warnings,
            contrast_checks,
        }
    }
}
