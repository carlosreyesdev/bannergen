use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, Wrap};

use crate::brand::FontStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitMode {
    Shrink,
    Truncate,
    None,
}

impl FitMode {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::to_ascii_lowercase).as_deref() {
            Some("shrink") => Self::Shrink,
            Some("truncate") => Self::Truncate,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum LetterSpacingSpec {
    #[default]
    None,
    Px(f32),
    Em(f32),
}

impl LetterSpacingSpec {
    pub fn parse(raw: Option<&str>) -> Self {
        let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::None;
        };
        if s.eq_ignore_ascii_case("normal") {
            return Self::None;
        }
        if let Some(em_str) = s.strip_suffix("em") {
            return em_str
                .trim()
                .parse::<f32>()
                .map(Self::Em)
                .unwrap_or(Self::None);
        }
        let px_str = s.strip_suffix("px").unwrap_or(s).trim();
        px_str
            .parse::<f32>()
            .map(Self::Px)
            .unwrap_or(Self::None)
    }

    pub fn to_em(self, font_size: f32) -> Option<f32> {
        match self {
            Self::None => None,
            Self::Px(px) if px.abs() > f32::EPSILON => Some(px / font_size.max(1.0)),
            Self::Em(em) if em.abs() > f32::EPSILON => Some(em),
            _ => None,
        }
    }
}

pub fn apply_text_transform(text: &str, transform: Option<&str>) -> String {
    match transform.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("uppercase") => text.to_uppercase(),
        Some("lowercase") => text.to_lowercase(),
        Some("capitalize") => {
            let mut out = String::with_capacity(text.len());
            let mut start_of_word = true;
            for ch in text.chars() {
                if ch.is_whitespace() {
                    start_of_word = true;
                    out.push(ch);
                } else if start_of_word {
                    for upper in ch.to_uppercase() {
                        out.push(upper);
                    }
                    start_of_word = false;
                } else {
                    out.push(ch);
                }
            }
            out
        }
        _ => text.to_string(),
    }
}

#[derive(Debug, Clone)]
pub struct TextLayoutRequest {
    pub text: String,
    pub font_family: String,
    pub weight: u16,
    pub style: FontStyle,
    pub letter_spacing: LetterSpacingSpec,
    pub initial_size: f32,
    pub min_size: f32,
    pub max_width: f32,
    pub max_lines: usize,
    pub line_height_multiplier: f32,
    pub fit_mode: FitMode,
}

#[derive(Debug, Clone)]
pub struct TextLayoutResult {
    pub lines: Vec<String>,
    pub font_size: f32,
    pub line_height: f32,
    pub truncated: bool,
    pub shrunk: bool,
}

#[allow(clippy::too_many_arguments)]
fn shape_lines(
    font_system: &mut FontSystem,
    text: &str,
    font_family: &str,
    weight: u16,
    style: FontStyle,
    letter_spacing: LetterSpacingSpec,
    font_size: f32,
    line_height_multiplier: f32,
    max_width: f32,
) -> Vec<(String, f32)> {
    let line_height = (font_size * line_height_multiplier).max(1.0);
    let mut buffer = Buffer::new(font_system, Metrics::new(font_size, line_height));
    buffer.set_size(font_system, Some(max_width.max(10.0)), None);
    buffer.set_wrap(font_system, Wrap::WordOrGlyph);

    let cosmic_style = match style {
        FontStyle::Normal => Style::Normal,
        FontStyle::Italic => Style::Italic,
    };
    let mut attrs = Attrs::new()
        .family(Family::Name(font_family))
        .weight(Weight(weight))
        .style(cosmic_style);
    if let Some(ls_em) = letter_spacing.to_em(font_size) {
        attrs = attrs.letter_spacing(ls_em);
    }
    buffer.set_text(font_system, text, &attrs, Shaping::Advanced);
    buffer.shape_until_scroll(font_system, false);

    let mut out = Vec::new();
    for run in buffer.layout_runs() {
        if run.glyphs.is_empty() {
            out.push((String::new(), 0.0));
            continue;
        }
        let min_start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
        let max_end = run
            .glyphs
            .iter()
            .map(|g| g.end)
            .max()
            .unwrap_or(run.text.len());
        let slice = run
            .text
            .get(min_start..max_end)
            .unwrap_or(run.text)
            .trim_end();
        out.push((slice.to_string(), run.line_w));
    }

    if out.is_empty() && !text.is_empty() {
        out.push((text.to_string(), 0.0));
    }
    out
}

fn fits_within(shaped: &[(String, f32)], max_lines: usize, max_width: f32) -> bool {
    shaped.len() <= max_lines && shaped.iter().all(|(_, w)| *w <= max_width + 1.0)
}

#[allow(clippy::too_many_arguments)]
fn truncate_with_ellipsis(
    font_system: &mut FontSystem,
    line: &str,
    font_family: &str,
    weight: u16,
    style: FontStyle,
    letter_spacing: LetterSpacingSpec,
    font_size: f32,
    line_height_multiplier: f32,
    max_width: f32,
) -> String {
    let chars: Vec<char> = line.trim_end().chars().collect();
    for len in (1..=chars.len()).rev() {
        let candidate: String = chars[..len]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_string()
            + "…";
        let shaped = shape_lines(
            font_system,
            &candidate,
            font_family,
            weight,
            style,
            letter_spacing,
            font_size,
            line_height_multiplier,
            max_width,
        );
        if shaped.len() <= 1 && shaped.first().map(|(_, w)| *w).unwrap_or(0.0) <= max_width + 1.0 {
            return candidate;
        }
    }
    "…".to_string()
}

pub fn layout_text(font_system: &mut FontSystem, req: &TextLayoutRequest) -> TextLayoutResult {
    let trimmed = req.text.trim();
    if trimmed.is_empty() {
        return TextLayoutResult {
            lines: vec![],
            font_size: req.initial_size,
            line_height: req.initial_size * req.line_height_multiplier,
            truncated: false,
            shrunk: false,
        };
    }

    let max_lines = req.max_lines.max(1);
    let min_size = req.min_size.min(req.initial_size).max(8.0);
    let mut chosen_size = req.initial_size;
    let mut shaped = shape_lines(
        font_system,
        trimmed,
        &req.font_family,
        req.weight,
        req.style,
        req.letter_spacing,
        chosen_size,
        req.line_height_multiplier,
        req.max_width,
    );

    let mut shrunk = false;
    if req.fit_mode == FitMode::Shrink && !fits_within(&shaped, max_lines, req.max_width) {
        let mut lo = min_size;
        let mut hi = req.initial_size;
        let mut best_size = min_size;
        let mut best_shaped = shape_lines(
            font_system,
            trimmed,
            &req.font_family,
            req.weight,
            req.style,
            req.letter_spacing,
            min_size,
            req.line_height_multiplier,
            req.max_width,
        );

        for _ in 0..10 {
            let mid = (lo + hi) * 0.5;
            let attempt = shape_lines(
                font_system,
                trimmed,
                &req.font_family,
                req.weight,
                req.style,
                req.letter_spacing,
                mid,
                req.line_height_multiplier,
                req.max_width,
            );
            if fits_within(&attempt, max_lines, req.max_width) {
                best_size = mid;
                best_shaped = attempt;
                lo = mid;
            } else {
                hi = mid;
            }
        }

        chosen_size = (best_size * 2.0).floor() / 2.0;
        shaped = best_shaped;
        shrunk = chosen_size < req.initial_size - 0.1;
    }

    let mut truncated = false;
    let mut lines: Vec<String> = shaped.into_iter().map(|(s, _)| s).collect();

    if lines.len() > max_lines {
        truncated = true;
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = truncate_with_ellipsis(
                font_system,
                last,
                &req.font_family,
                req.weight,
                req.style,
                req.letter_spacing,
                chosen_size,
                req.line_height_multiplier,
                req.max_width,
            );
        }
    } else if req.fit_mode == FitMode::Truncate && lines.len() == 1 {
        // Check if single line still overflowed max_width
        let check = shape_lines(
            font_system,
            &lines[0],
            &req.font_family,
            req.weight,
            req.style,
            req.letter_spacing,
            chosen_size,
            req.line_height_multiplier,
            req.max_width,
        );
        if !fits_within(&check, 1, req.max_width) {
            truncated = true;
            lines[0] = truncate_with_ellipsis(
                font_system,
                &lines[0],
                &req.font_family,
                req.weight,
                req.style,
                req.letter_spacing,
                chosen_size,
                req.line_height_multiplier,
                req.max_width,
            );
        }
    }

    TextLayoutResult {
        lines,
        font_size: chosen_size,
        line_height: chosen_size * req.line_height_multiplier,
        truncated,
        shrunk,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_letter_spacing_units_and_converts_to_em() {
        assert_eq!(LetterSpacingSpec::parse(None), LetterSpacingSpec::None);
        assert_eq!(
            LetterSpacingSpec::parse(Some("normal")),
            LetterSpacingSpec::None
        );
        assert_eq!(
            LetterSpacingSpec::parse(Some("4")),
            LetterSpacingSpec::Px(4.0)
        );
        assert_eq!(
            LetterSpacingSpec::parse(Some("6px")),
            LetterSpacingSpec::Px(6.0)
        );
        assert_eq!(
            LetterSpacingSpec::parse(Some("0.15em")),
            LetterSpacingSpec::Em(0.15)
        );

        assert!((LetterSpacingSpec::Px(8.0).to_em(32.0).unwrap() - 0.25).abs() < 1e-5);
        assert!((LetterSpacingSpec::Em(0.2).to_em(32.0).unwrap() - 0.2).abs() < 1e-5);
    }

    #[test]
    fn transforms_text_modes_correctly() {
        assert_eq!(
            apply_text_transform("hello world", Some("uppercase")),
            "HELLO WORLD"
        );
        assert_eq!(
            apply_text_transform("HELLO WORLD", Some("lowercase")),
            "hello world"
        );
        assert_eq!(
            apply_text_transform("design engineering · rust", Some("capitalize")),
            "Design Engineering · Rust"
        );
        assert_eq!(apply_text_transform("As Is", None), "As Is");
    }
}
