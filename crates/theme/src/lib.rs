//! One active theme per GPUI application. The caller owns the preference and the user data directory.
//!
//! Use [`apply`] with a file, JSON, or a Rust configuration. Read the current
//! theme through [`ActiveTheme::theme`].
//!
//! Use the same map for built-in overrides and application colors. Read either
//! through [`Colors::color`] on the resolved theme.
//!
//! ```
//! use treen_theme::ThemeConfig;
//!
//! let mut config = ThemeConfig::from_json(
//!     r##"{"colors":{"primary":"#1d4ed8","ball.run":"#15803d"}}"##,
//! )?;
//! config.colors.insert("ball.idle", config.colors.muted);
//! let theme = config.resolve()?;
//! assert_eq!(theme.color("primary"), Some(theme.primary));
//! assert!(theme.color("ball.run").is_some());
//! assert_eq!(theme.color("ball.idle"), Some(theme.muted));
//! assert_eq!(theme.color("ball.missing"), None);
//! # Ok::<_, Box<dyn std::error::Error>>(())
//! ```

#![warn(missing_docs)]

mod colors;
mod config;
mod motion;
mod palette;
mod platform;
mod source;
mod status;
mod tokens;

use std::ops::Deref;
use std::sync::{Arc, LazyLock};

use gpui::{App, Global, Hsla, Rems};

pub use colors::{ColorConfig, Colors};
pub use config::{ThemeAppearance, ThemeConfig, ThemeError};
pub use motion::{EntranceMotion, LoadingMotion, Motion, ScrollbarMotion};
pub use palette::ColorName;
pub use platform::{PlatformStyle, sync_motion};
pub use source::apply;
use status::ResolvedColors;
pub use status::{StatusColor, StatusStyle};
pub use tokens::{
    CONTAINER_SM, CONTAINER_XS, ComponentMetrics, ControlSize, ControlSizes, FIGURE_LG, FIGURE_MD, FIGURE_SM, Font,
    IconSizes, MAX_FONT_SIZE, MIN_FONT_SIZE, Radius, Spacing, Tokens, TypeScale, TypeStyle,
};

/// A read-only theme shared by the windows of one GPUI application.
/// Clone it to keep a snapshot for [`apply`]. Edit [`ThemeConfig`] before
/// resolving it so inherited colors and status styles follow the appearance.
///
/// ```compile_fail
/// use treen_theme::{ThemeAppearance, ThemeConfig};
/// let mut theme = ThemeConfig::default().resolve().unwrap();
/// theme.appearance = ThemeAppearance::Dark;
/// ```
#[derive(Clone, Debug)]
pub struct Theme(Arc<ResolvedTheme>);

#[derive(Debug)]
struct ResolvedTheme {
    name: String,
    appearance: ThemeAppearance,
    colors: ResolvedColors,
    icon: IconSizes<Rems>,
    tokens: Tokens,
}

impl Global for Theme {}

impl Deref for Theme {
    type Target = Colors;

    fn deref(&self) -> &Colors {
        &self.0.colors.palette
    }
}

impl Theme {
    /// Display name supplied by the host or the selected preset.
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// Base appearance used to select shades and inherited colors.
    pub fn appearance(&self) -> ThemeAppearance {
        self.0.appearance
    }

    /// Colors derived from one status pair when this theme was resolved.
    pub fn status(&self, color: StatusColor) -> &StatusStyle {
        &self.0.colors.statuses[color as usize]
    }

    /// Hover fill for controls with a secondary background.
    pub fn secondary_hover(&self) -> Hsla {
        self.secondary.blend(self.foreground.opacity(0.05))
    }

    /// A more prominent stroke for hovered controls and separators.
    pub fn strong_border(&self) -> Hsla {
        self.background
            .blend(self.border)
            .blend(self.foreground.opacity(if self.is_dark() { 0.24 } else { 0.08 }))
    }

    /// All resolved design tokens, including typography, component sizes and motion.
    pub fn tokens(&self) -> &Tokens {
        &self.0.tokens
    }

    /// Spacing scale for layouts in this application.
    pub fn space(&self) -> Spacing {
        self.tokens().spacing
    }

    /// Corner radii for controls and surfaces.
    pub fn radius(&self) -> Radius {
        self.tokens().radius
    }

    /// Icon sizes that scale with the current window's rem size.
    pub fn icon(&self) -> IconSizes<Rems> {
        self.0.icon
    }

    /// Named control sizes for this application.
    pub fn controls(&self) -> &ControlSizes {
        &self.tokens().control
    }

    /// Component dimensions shared by rendering and measurement.
    pub fn metrics(&self) -> &ComponentMetrics {
        &self.tokens().metrics
    }

    /// Replace the theme for this application and refresh all its windows.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
        cx.refresh_windows();
    }

    /// Whether the theme uses the dark preset as its base.
    pub fn is_dark(&self) -> bool {
        self.appearance() == ThemeAppearance::Dark
    }

    /// Choose a legible foreground for text drawn over a custom fill.
    pub fn foreground_on(&self, fill: Hsla) -> Hsla {
        colors::readable(self.foreground, self.background.blend(fill))
    }

    /// Badges and icons share a tinted background and a contrasting foreground.
    pub fn tint_background(&self, color: ColorName) -> Hsla {
        color.scale(if self.is_dark() { 950 } else { 50 })
    }

    /// Foreground for icons on a matching [`Self::tint_background`].
    pub fn tint_foreground(&self, color: ColorName) -> Hsla {
        color.scale(if self.is_dark() { 300 } else { 600 })
    }

    /// Small badge text needs a darker shade than icons on the same light tint.
    pub fn badge_foreground(&self, color: ColorName) -> Hsla {
        if self.is_dark() {
            self.tint_foreground(color)
        } else {
            color.scale(700)
        }
    }

    /// Outline color for a tinted surface in this appearance.
    pub fn tint_border(&self, color: ColorName) -> Hsla {
        color.scale(if self.is_dark() { 800 } else { 200 })
    }

    /// Resolved font families, features and window text scale.
    pub fn font(&self) -> &Font {
        &self.tokens().font
    }

    /// Type styles for headings and small text.
    pub fn typography(&self) -> &TypeScale {
        &self.tokens().typography
    }

    /// Animation timings and curves. Check the application's reduced-motion preference before animating.
    pub fn motion_tokens(&self) -> &Motion {
        &self.tokens().motion
    }
}

static DEFAULT_THEME: LazyLock<Theme> = LazyLock::new(|| {
    ThemeConfig::default()
        .resolve()
        .expect("the bundled Treen theme must have valid metrics")
});

/// Read the application's installed theme, or the built-in light theme before initialization.
pub trait ActiveTheme {
    /// Borrow the current theme without installing one or modifying the application.
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.try_global::<Theme>().unwrap_or_else(|| {
            #[cfg(debug_assertions)]
            {
                static WARN: std::sync::Once = std::sync::Once::new();
                WARN.call_once(|| {
                    log::warn!(
                        "Using the default light theme before initialization. Call treen::init or theme::apply."
                    );
                });
            }
            &DEFAULT_THEME
        })
    }
}

/// Initialize the default palette. Hosts with a custom theme can call [`apply`] directly.
pub fn init(cx: &mut App) {
    DEFAULT_THEME.clone().install(cx);
}

#[cfg(test)]
mod tests;
