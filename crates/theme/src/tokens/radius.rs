use gpui::Pixels;
use serde::Deserialize;

/// Corner radii in logical pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Radius {
    /// Small corner radius.
    pub sm: Pixels,
    /// Medium corner radius.
    pub md: Pixels,
    /// Large corner radius.
    pub lg: Pixels,
    /// Extra-large corner radius.
    pub xl: Pixels,
}

impl Radius {
    pub(super) fn validate(self) -> Result<(), String> {
        super::validate_lengths([self.sm, self.md, self.lg, self.xl])
    }
}
