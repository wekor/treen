//! Shared rendering styles derived once when a theme is resolved.

use gpui::Hsla;

use crate::{Colors, ThemeAppearance, colors::readable};

/// Semantic status shared by buttons, badges, alerts and other controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusColor {
    /// A successful outcome.
    Success,
    /// A condition that needs attention.
    Warning,
    /// An informational message.
    Info,
    /// A destructive action or error.
    Destructive,
}

/// Read-only treatments for a status pair. Only the fill and its foreground
/// are theme inputs. The remaining values follow the fill and appearance.
#[derive(Clone, Copy, Debug)]
pub struct StatusStyle {
    /// Solid fill.
    pub fill: Hsla,
    /// Text and icons on a solid fill.
    pub foreground: Hsla,
    /// Hovered solid fill.
    pub hover: Hsla,
    /// Pressed solid fill.
    pub active: Hsla,
    /// Text and icons on ordinary and tinted surfaces.
    pub text: Hsla,
    /// Tinted surface for badges and buttons.
    pub soft: Hsla,
    /// Hovered or pressed tinted surface.
    pub soft_hover: Hsla,
}

impl StatusStyle {
    fn new(role: StatusColor, c: &Colors, mode: ThemeAppearance) -> Self {
        let (fill, foreground) = match role {
            StatusColor::Success => (c.success, c.success_foreground),
            StatusColor::Warning => (c.warning, c.warning_foreground),
            StatusColor::Info => (c.info, c.info_foreground),
            StatusColor::Destructive => (c.destructive, c.destructive_foreground),
        };
        // All status tints follow the shadcn/ui Base Nova destructive button.
        let (soft, soft_hover) = match mode {
            ThemeAppearance::Light => (fill.opacity(0.1), fill.opacity(0.2)),
            ThemeAppearance::Dark => (fill.opacity(0.2), fill.opacity(0.3)),
        };
        // Base Nova uses text-destructive. Other status labels also appear
        // on muted rows, so check the strongest tint there and on the page.
        let text = match role {
            StatusColor::Destructive => readable(fill, c.background),
            _ => {
                let muted = c.background.blend(c.muted);
                let ink = readable(fill, muted.blend(soft_hover));
                readable(ink, c.background.blend(soft_hover))
            }
        };
        let shade = |step: f32| Hsla {
            l: fill.l + if fill.l < 0.18 { step } else { -step },
            ..fill
        };
        Self {
            fill,
            foreground,
            text,
            soft,
            soft_hover,
            hover: shade(0.035),
            active: shade(0.065),
        }
    }
}

#[derive(Debug)]
pub(super) struct ResolvedColors {
    pub palette: Colors,
    pub statuses: [StatusStyle; 4],
}

impl ResolvedColors {
    pub fn new(palette: Colors, mode: ThemeAppearance) -> Self {
        use StatusColor::*;
        let statuses = [Success, Warning, Info, Destructive].map(|role| StatusStyle::new(role, &palette, mode));
        Self { palette, statuses }
    }
}
