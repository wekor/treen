use gpui::{FontFeatures, FontWeight, Pixels, Rems, SharedString, rems};
use serde::Deserialize;

const SYSTEM_MONO: &str = if cfg!(target_os = "windows") {
    "Consolas"
} else {
    "Menlo"
};

/// Smallest supported window rem size in logical pixels.
pub const MIN_FONT_SIZE: f32 = 14.;
/// Largest supported window rem size in logical pixels.
pub const MAX_FONT_SIZE: f32 = 18.;
const BASE_REM_SIZE: f32 = 16.;

/// Theme authors specify text and icon sizes in pixels at the default window scale.
pub(super) fn scaled_rems(size: Pixels) -> Rems {
    rems(f32::from(size) / BASE_REM_SIZE)
}

/// Application fonts and the default text style inherited by window content.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    /// Primary font family for interface text.
    pub family: SharedString,
    /// Monospaced family for code and tabular content.
    pub mono: SharedString,
    /// The window's rem unit, shared by all text sizes.
    pub size: Pixels,
    body_size: Pixels,
    body_weight: FontWeight,
    body_line_height: f32,
    /// OpenType features applied to window text.
    pub features: FontFeatures,
}

impl Font {
    /// The window, ordinary copy, muted copy and inline code share the same metrics.
    pub fn body(&self) -> TypeStyle {
        TypeStyle {
            font_size: self.body_size,
            weight: self.body_weight,
            line_height: self.body_line_height,
        }
    }

    /// Ordinary text inherits this size from the window.
    pub fn body_size(&self) -> Rems {
        self.body().text_size()
    }

    /// Window text scale relative to the sizes in the theme file.
    pub fn scale(&self) -> f32 {
        f32::from(self.size) / BASE_REM_SIZE
    }

    pub(super) fn resolve_families(&mut self) -> Result<(), String> {
        for family in [&self.family, &self.mono] {
            if family.trim().is_empty() || family.chars().any(char::is_control) {
                return Err("invalid font family".into());
            }
        }
        if self.mono.as_ref() == "system" {
            self.mono = SYSTEM_MONO.into();
        }
        if self.family.as_ref() == "system" {
            self.family = ".SystemUIFont".into();
        }
        Ok(())
    }
}

/// A line height is a multiple of its own text size, including after a rem change.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TypeStyle {
    font_size: Pixels,
    /// Font weight used for this style.
    pub weight: FontWeight,
    /// Line height as a multiple of the scaled font size.
    pub line_height: f32,
}

impl TypeStyle {
    /// Font size in rem units, scaled by the active window.
    pub fn text_size(self) -> Rems {
        scaled_rems(self.font_size)
    }

    fn validate(self, name: &str, rem: Pixels) -> Result<(), String> {
        let size = f32::from(self.text_size().to_pixels(rem));
        if size <= 0. || !(size * self.line_height).is_finite() || self.line_height < 1. {
            return Err(format!("invalid font size or line height for {name}"));
        }
        if !(100.0..=900.0).contains(&self.weight.0) {
            return Err(format!("invalid font weight for {name}"));
        }
        Ok(())
    }
}

/// Heading and small text styles expressed relative to the window rem size.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeScale {
    /// Line height for field labels and the minimum for card headings, in multiples of the text size.
    pub leading_snug: f32,
    /// Top-level heading.
    pub h1: TypeStyle,
    /// Section heading.
    pub h2: TypeStyle,
    /// Subsection heading.
    pub h3: TypeStyle,
    /// Fourth-level heading.
    pub h4: TypeStyle,
    /// Small supporting text.
    pub small: TypeStyle,
}

impl TypeScale {
    pub(super) fn validate(&self, font: &Font) -> Result<(), String> {
        if !(MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&f32::from(font.size)) {
            return Err(format!(
                "font size must be between {MIN_FONT_SIZE} and {MAX_FONT_SIZE} pixels"
            ));
        }
        let label_size = font.body_size().to_pixels(font.size);
        let title_size = self.h4.text_size().to_pixels(font.size);
        if self.leading_snug < 1. || !(f32::from(label_size.max(title_size)) * self.leading_snug).is_finite() {
            return Err("typography.leading_snug must be at least 1 and yield a finite line height".into());
        }
        for (name, style) in [
            ("font.body", font.body()),
            ("typography.h1", self.h1),
            ("typography.h2", self.h2),
            ("typography.h3", self.h3),
            ("typography.h4", self.h4),
            ("typography.small", self.small),
        ] {
            style.validate(name, font.size)?;
        }
        Ok(())
    }
}
