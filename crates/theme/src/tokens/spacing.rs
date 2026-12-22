use gpui::Pixels;
use serde::Deserialize;

/// Spacing scale for padding, margins and gaps in logical pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    /// Extra-extra-small spacing.
    pub xxs: Pixels,
    /// Extra-small spacing.
    pub xs: Pixels,
    /// Small spacing.
    pub sm: Pixels,
    /// Medium spacing.
    pub md: Pixels,
    /// Large spacing.
    pub lg: Pixels,
    /// Extra-large spacing.
    pub xl: Pixels,
    /// Extra-extra-large spacing.
    pub xxl: Pixels,
}

impl Spacing {
    pub(super) fn validate(self) -> Result<(), String> {
        super::validate_lengths([self.xxs, self.xs, self.sm, self.md, self.lg, self.xl, self.xxl])
    }
}
