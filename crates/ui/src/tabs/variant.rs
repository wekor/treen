//! Appearance only. All variants use the same tab list, content and focus targets.

use super::TabLayout;
use crate::{Size, style::BORDER_WIDTH};
use gpui::{prelude::FluentBuilder as _, *};
use treen_base::Pressable;
use treen_theme::Theme;

/// The appearance of a [`TabBar`](super::TabBar), independent of its width and counts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TabVariant {
    /// A raised selection on a muted track.
    #[default]
    Segmented,
    /// A line that follows the selected label.
    Underline,
    /// A solid, fully rounded selection.
    Pill,
    /// A group with a shared outline and dividers.
    Outline,
    /// Text separated by short vertical rules.
    Plain,
    /// The selected tab joins the surface below the strip.
    Folder,
}

impl TabLayout {
    pub(super) fn bar(&self, bar: Stateful<Div>, size: Size) -> Stateful<Div> {
        let theme = &self.theme;
        let space = theme.space();
        match self.variant {
            TabVariant::Segmented => {
                let inset = match size {
                    Size::XSmall | Size::Small => space.s2,
                    _ => size.control_gap(theme) * 0.5,
                };
                bar.p(inset).rounded(theme.radius().r10).bg(theme.muted)
            }
            TabVariant::Underline | TabVariant::Pill => bar.gap(space.s4),
            TabVariant::Outline => bar
                .p(BORDER_WIDTH)
                .gap(BORDER_WIDTH)
                .rounded(theme.radius().r8)
                .bg(theme.border),
            TabVariant::Plain => bar,
            TabVariant::Folder => bar
                .bg(theme.muted)
                .when(!self.vertical, |bar| {
                    bar.rounded_t(theme.radius().r10).pt(space.s4).px(space.s4)
                })
                .when(self.vertical, |bar| {
                    bar.py(space.s4)
                        .when(self.rtl, |bar| bar.pr(space.s4).rounded_r(theme.radius().r10))
                        .when(!self.rtl, |bar| bar.pl(space.s4).rounded_l(theme.radius().r10))
                })
                .gap(space.s2),
        }
    }

    pub(super) fn tab(&self, tab: Pressable, picked: bool, first: bool, last: bool) -> Pressable {
        let theme = &self.theme;
        let radius = theme.radius().r8;
        let tab = tab
            .border(BORDER_WIDTH)
            .border_color(transparent_black())
            .text_color(if picked {
                theme.foreground
            } else {
                theme.foreground.opacity(0.6)
            });
        let inner = (radius - BORDER_WIDTH).max(px(0.));
        match self.variant {
            TabVariant::Segmented | TabVariant::Underline => tab.rounded(radius),
            TabVariant::Pill => tab
                .rounded_full()
                .when(picked, |tab| tab.bg(theme.primary).text_color(theme.primary_foreground)),
            TabVariant::Outline => tab
                .when(first && !self.vertical, |tab| tab.rounded_l(inner))
                .when(last && !self.vertical, |tab| tab.rounded_r(inner))
                .when(first && self.vertical, |tab| tab.rounded_t(inner))
                .when(last && self.vertical, |tab| tab.rounded_b(inner))
                .bg(theme.background)
                .when(picked, |tab| {
                    tab.bg(theme.accent)
                        .border_color(theme.primary)
                        .text_color(theme.accent_foreground)
                }),
            TabVariant::Plain => tab.when(!first, |tab| {
                tab.child(
                    div()
                        .absolute()
                        .when(!self.vertical, |d| d.left_0().w(BORDER_WIDTH).h(relative(0.5)))
                        .when(self.vertical, |d| {
                            d.top_0().left(relative(0.25)).h(BORDER_WIDTH).w(relative(0.5))
                        })
                        .bg(theme.border),
                )
            }),
            TabVariant::Folder => tab
                .when(!self.vertical, |tab| tab.rounded_t(radius))
                .when(self.vertical && self.rtl, |tab| tab.rounded_r(radius))
                .when(self.vertical && !self.rtl, |tab| tab.rounded_l(radius))
                .when(picked, |tab| tab.bg(theme.background)),
        }
    }
}

impl TabVariant {
    pub(super) fn count_color(self, picked: bool, theme: &Theme) -> Hsla {
        match (self, picked) {
            (TabVariant::Pill, true) => theme.primary_foreground,
            (TabVariant::Outline, true) => theme.accent_foreground,
            _ => theme.muted_foreground,
        }
    }
}
