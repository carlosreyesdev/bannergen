use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileConfig {
    pub brand: PathBuf,
    pub template: String,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub avatar: Option<PathBuf>,
    /// Output pixel scale multiplier (e.g. 2.0 for @2x HiDPI/Retina; default 1.0)
    #[serde(default)]
    pub scale: Option<f32>,
    /// Supersampling anti-aliasing factor (1..=4; omit for automatic 2x SSAA at 1x)
    #[serde(default)]
    pub supersample: Option<u32>,
    /// Enable gradient anti-banding dithering (default: true)
    #[serde(default)]
    pub dither: Option<bool>,
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    #[serde(default)]
    pub assets: BTreeMap<String, PathBuf>,
    #[serde(default)]
    pub presets: Vec<String>,
    #[serde(default)]
    pub overrides: BTreeMap<String, PresetOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub struct PresetOverride {
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub scale: Option<f32>,
    #[serde(default)]
    pub supersample: Option<u32>,
    #[serde(default)]
    pub dither: Option<bool>,
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    #[serde(default)]
    pub assets: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Clone)]
pub struct LoadedProfile {
    pub config: ProfileConfig,
    pub base_dir: PathBuf,
    pub source_path: PathBuf,
}

impl LoadedProfile {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read profile file: {}", path.display()))?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let config: ProfileConfig = match ext.as_str() {
            "yaml" | "yml" => serde_yaml::from_str(&raw)
                .with_context(|| format!("Failed to parse YAML profile: {}", path.display()))?,
            _ => serde_json::from_str(&raw)
                .with_context(|| format!("Failed to parse JSON profile: {}", path.display()))?,
        };

        let base_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        Ok(Self {
            config,
            base_dir,
            source_path: path.to_path_buf(),
        })
    }

    pub fn resolve_path(&self, rel_or_abs: &Path) -> PathBuf {
        if rel_or_abs.is_absolute() {
            rel_or_abs.to_path_buf()
        } else {
            self.base_dir.join(rel_or_abs)
        }
    }
}
