//! Theme tokens and the order in which their values are checked.

mod control;
mod icon;
mod metrics;
mod radius;
mod spacing;
mod typography;

pub use control::{ControlSize, ControlSizes};
pub use icon::IconSizes;
pub use metrics::{CONTAINER_SM, CONTAINER_XS, ComponentMetrics, FIGURE_LG, FIGURE_MD, FIGURE_SM};
pub use radius::Radius;
pub use spacing::Spacing;
pub use typography::{Font, MAX_FONT_SIZE, MIN_FONT_SIZE, TypeScale, TypeStyle};

use gpui::Pixels;
use serde::Deserialize;

/// Theme values shared by layout, painting and animation.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    /// Opacity of disabled controls. Loading feedback and decorations are independent.
    #[serde(default = "default_disabled_opacity")]
    pub disabled_opacity: f32,
    /// Distances between elements and their contents.
    pub spacing: Spacing,
    /// Corner radii for controls and surfaces.
    pub radius: Radius,
    /// Icon sizes at the default window text scale.
    pub icon: IconSizes<Pixels>,
    /// Window font and default body style.
    pub font: Font,
    /// Named text styles for headings and supporting text.
    pub typography: TypeScale,
    /// Control heights, label sizes and progress track thicknesses.
    pub control: ControlSizes,
    /// Shared dimensions for component layout and hit testing.
    pub metrics: ComponentMetrics,
    /// Animation durations, easing and spring settings.
    #[serde(default)]
    pub motion: crate::Motion,
}

fn default_disabled_opacity() -> f32 {
    0.5
}

fn validate_lengths(values: impl IntoIterator<Item = Pixels>) -> Result<(), String> {
    for value in values {
        if !(0.0..=128.0).contains(&f32::from(value)) {
            return Err("spacing and radius must be between 0 and 128 pixels".into());
        }
    }
    Ok(())
}

impl Tokens {
    pub(crate) fn validate(&mut self) -> Result<(), String> {
        self.motion.validate()?;
        if !(0.0..=1.0).contains(&self.disabled_opacity) {
            return Err("disabled_opacity must be between 0 and 1".into());
        }
        self.spacing.validate()?;
        self.radius.validate()?;
        self.icon.validate()?;
        self.typography.validate(&self.font)?;
        self.metrics.validate()?;
        self.control.validate(self.font.scale())?;
        self.font.resolve_families()
    }
}
