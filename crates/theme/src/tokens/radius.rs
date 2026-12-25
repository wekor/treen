use gpui::Pixels;
use serde::Deserialize;

/// Independent corner radii in logical pixels.
/// Each suffix is the default value. Themes can override each step independently.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Radius {
    /// Calendar cells and keycaps.
    pub r6: Pixels,
    /// Compact controls and menu items.
    pub r8: Pixels,
    /// Regular controls and popovers.
    pub r10: Pixels,
    /// Cards and dialogs.
    pub r14: Pixels,
    /// Notification cards.
    pub r18: Pixels,
    /// Large surfaces with a default radius of 22 px.
    pub r22: Pixels,
    /// Large surfaces with a default radius of 26 px.
    pub r26: Pixels,
}

impl Radius {
    pub(super) fn validate(self) -> Result<(), String> {
        super::validate_lengths([self.r6, self.r8, self.r10, self.r14, self.r18, self.r22, self.r26])
    }
}
