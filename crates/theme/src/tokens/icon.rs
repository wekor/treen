use super::typography::scaled_rems;
use gpui::{Pixels, Rems};
use serde::Deserialize;

/// Icon sizes in logical pixels in a theme document and in rems on the active theme.
/// Each suffix is the default size at a 16 px window rem.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IconSizes<Length> {
    /// Extra-small icons.
    pub i12: Length,
    /// Small icons.
    pub i14: Length,
    /// Regular icons, including menu and command items.
    pub i16: Length,
    /// Intermediate size between regular and large icons.
    pub i20: Length,
    /// Large icons.
    pub i24: Length,
}

impl IconSizes<Pixels> {
    pub(super) fn validate(self) -> Result<(), String> {
        for (name, size) in [
            ("i12", self.i12),
            ("i14", self.i14),
            ("i16", self.i16),
            ("i20", self.i20),
            ("i24", self.i24),
        ] {
            if !f32::from(size).is_finite() || size <= Pixels::ZERO {
                return Err(format!("icon.{name} must be a finite positive length"));
            }
        }
        Ok(())
    }

    pub(crate) fn to_rems(self) -> IconSizes<Rems> {
        IconSizes {
            i12: scaled_rems(self.i12),
            i14: scaled_rems(self.i14),
            i16: scaled_rems(self.i16),
            i20: scaled_rems(self.i20),
            i24: scaled_rems(self.i24),
        }
    }
}
