use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContrastCheck {
    pub pair: String,
    pub foreground: String,
    pub background: String,
    pub ratio: f64,
    pub min_required: f64,
    pub passes: bool,
}

fn srgb_channel_to_linear(channel: f64) -> f64 {
    if channel <= 0.03928 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

pub fn parse_css_color(input: &str) -> Result<csscolorparser::Color> {
    csscolorparser::parse(input)
        .with_context(|| format!("Invalid CSS color value: '{input}'"))
}

pub fn relative_luminance(color: &csscolorparser::Color) -> f64 {
    let r = srgb_channel_to_linear(f64::from(color.r));
    let g = srgb_channel_to_linear(f64::from(color.g));
    let b = srgb_channel_to_linear(f64::from(color.b));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast_ratio(fg: &str, bg: &str) -> Result<f64> {
    let fg_color = parse_css_color(fg)?;
    let bg_color = parse_css_color(bg)?;

    let l1 = relative_luminance(&fg_color);
    let l2 = relative_luminance(&bg_color);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };

    Ok(((lighter + 0.05) / (darker + 0.05) * 100.0).round() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_and_white_contrast_is_21() {
        let ratio = contrast_ratio("#000000", "#FFFFFF").unwrap();
        assert!((ratio - 21.0).abs() < 0.01);
    }

    #[test]
    fn same_color_contrast_is_1() {
        let ratio = contrast_ratio("#38BDF8", "#38BDF8").unwrap();
        assert!((ratio - 1.0).abs() < 0.01);
    }
}
