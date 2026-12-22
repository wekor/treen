//! Logical order shared by horizontal keyboard navigation and host layouts.

use gpui::{App, Global, TextAlign};

/// Application layout direction for controls and host layouts.
/// Defaults to left-to-right. The host owns the locale and direction separately.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LayoutDirection {
    /// Place the start of a row on the left.
    #[default]
    Ltr,
    /// Place the start of a row on the right.
    Rtl,
}

impl Global for LayoutDirection {}

impl LayoutDirection {
    /// Read the app-wide setting without requiring initialization.
    pub fn global(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }

    /// Update the default for direction-aware views and redraw open windows.
    pub fn set_global(self, cx: &mut App) {
        if self != Self::global(cx) {
            cx.set_global(self);
            cx.refresh_windows();
        }
    }

    /// Return whether rows start on the right.
    pub fn is_rtl(self) -> bool {
        self == Self::Rtl
    }

    /// Align text to the logical start of a row.
    pub fn text_align(self) -> TextAlign {
        if self.is_rtl() {
            TextAlign::Right
        } else {
            TextAlign::Left
        }
    }
}
