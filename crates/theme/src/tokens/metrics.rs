use gpui::{Pixels, Rems, px, rems};
use serde::Deserialize;

/// Extra-small container width (320 logical pixels at the default font size).
pub const CONTAINER_XS: Rems = rems(20.);
/// Small container width (384 logical pixels at the default font size).
pub const CONTAINER_SM: Rems = rems(24.);

/// Component dimensions in logical pixels, independent of the window's text scale.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComponentMetrics {
    /// Thickness of the inset keyboard focus ring on rows and other large targets.
    pub focus_ring_width: Pixels,
    /// Width of the outer focus halo on text fields and compact controls.
    pub focus_halo_width: Pixels,
    /// Width of the outer halo on fields with a validation error.
    pub invalid_halo_width: Pixels,
    /// Minimum height of a regular data row.
    pub table_row_height: Pixels,
    /// Minimum height of a compact data row.
    pub table_compact_row_height: Pixels,
    /// Minimum height of the header, which grows to fit the sort control.
    pub table_header_height: Pixels,
    /// Width of the interactive strip centered on a pane divider.
    pub splitter_hit_size: Pixels,
    /// Minimum length of a scroll thumb along its axis.
    pub scrollbar_min_thumb: Pixels,
    /// Maximum width of a notification card.
    pub notification_width: Pixels,
    /// Vertical offset between stacked notification cards.
    pub notification_gap: Pixels,
}

impl ComponentMetrics {
    pub(super) fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("focus_ring_width", self.focus_ring_width),
            ("focus_halo_width", self.focus_halo_width),
            ("invalid_halo_width", self.invalid_halo_width),
            ("table_row_height", self.table_row_height),
            ("table_compact_row_height", self.table_compact_row_height),
            ("table_header_height", self.table_header_height),
            ("splitter_hit_size", self.splitter_hit_size),
            ("scrollbar_min_thumb", self.scrollbar_min_thumb),
            ("notification_width", self.notification_width),
        ] {
            if !f32::from(value).is_finite() || value <= Pixels::ZERO {
                return Err(format!("metrics.{name} must be a finite positive length"));
            }
        }
        if self.table_compact_row_height > self.table_row_height {
            return Err("compact table rows cannot be taller than regular rows".into());
        }
        if !f32::from(self.notification_gap).is_finite() || self.notification_gap < Pixels::ZERO {
            return Err("metrics.notification_gap must be a finite non-negative length".into());
        }
        Ok(())
    }
}

/// Small square illustration or avatar size.
pub const FIGURE_SM: Pixels = px(28.);
/// Default square illustration or avatar size.
pub const FIGURE_MD: Pixels = px(32.);
/// Large square illustration or avatar size.
pub const FIGURE_LG: Pixels = px(36.);
