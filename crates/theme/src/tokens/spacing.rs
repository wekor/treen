use gpui::Pixels;
use serde::Deserialize;

/// Spacing scale for padding, margins and gaps in logical pixels.
/// Each suffix is the default value. Themes can override each step independently.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    /// Tight gaps between adjacent controls.
    pub s2: Pixels,
    /// Menu padding and compact control gaps.
    pub s4: Pixels,
    /// Gap between an icon and a label in a regular button.
    pub s6: Pixels,
    /// Sidebar group padding and table cell insets.
    pub s8: Pixels,
    /// Horizontal padding for regular text fields.
    pub s10: Pixels,
    /// Compact card padding and notification content gaps.
    pub s12: Pixels,
    /// Regular card and dialog padding.
    pub s16: Pixels,
    /// Gap between form groups.
    pub s20: Pixels,
    /// Large card and empty state padding.
    pub s24: Pixels,
    /// Page margins and space reserved for trailing controls.
    pub s32: Pixels,
}

impl Spacing {
    pub(super) fn validate(self) -> Result<(), String> {
        super::validate_lengths([
            self.s2, self.s4, self.s6, self.s8, self.s10, self.s12, self.s16, self.s20, self.s24, self.s32,
        ])
    }
}
