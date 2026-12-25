use super::typography::scaled_rems;
use gpui::{Pixels, Rems};
use serde::Deserialize;

/// Heights are fixed. Text follows the window's rem size, relative to a 16px base.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSize {
    /// Outer height including borders, in logical pixels.
    pub height: Pixels,
    /// Track thickness. Circular indicators use twice this value as their diameter.
    pub progress_height: Pixels,
    /// Text size in pixels at the default 16-pixel rem.
    pub font_size: Pixels,
}

impl ControlSize {
    /// Font size in rem units, scaled by the active window.
    pub fn text_size(self) -> Rems {
        scaled_rems(self.font_size)
    }
}

/// Control presets from extra small to large.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSizes {
    /// Extra-small controls.
    pub xs: ControlSize,
    /// Small controls.
    pub sm: ControlSize,
    /// Default controls.
    pub md: ControlSize,
    /// Large controls.
    pub lg: ControlSize,
}

impl ControlSizes {
    pub(super) fn validate(&self, font_scale: f32) -> Result<(), String> {
        for (step, size) in [("xs", self.xs), ("sm", self.sm), ("md", self.md), ("lg", self.lg)] {
            if !(1.0..=128.0).contains(&f32::from(size.progress_height)) {
                return Err(format!("invalid progress height for control.{step}"));
            }
            let height = f32::from(size.height);
            let text = f32::from(size.font_size);
            // Leave room for a line of text, the two borders and the control's icon.
            let line = text * font_scale * 1.25;
            if !(0.0 < text && line + 2. <= height && (20.0..=128.0).contains(&height)) {
                return Err(format!("invalid height or font size for control.{step}"));
            }
        }
        Ok(())
    }
}
