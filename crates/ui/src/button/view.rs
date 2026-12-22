//! Layout, content and GPUI rendering for a button.

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use super::{Button, ButtonVariant, variant::Palette};
use crate::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, Spinner, Tooltip};

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Links follow the surrounding text's line height.
        let bare = matches!(self.variant, ButtonVariant::Link);
        let alone = self.label.is_none() && self.children.is_empty() && !self.dropdown_caret;
        let theme = cx.theme();
        let control = self.size.control(theme);
        let height = control.height;
        let pad = self.size.control_padding(theme);
        let icon_pad = self.size.icon_padding(theme);
        // A small square can fit a full-size icon when there is no label beside it.
        let icon_size = if alone && self.size == Size::Small {
            Size::Medium
        } else {
            self.size.control_icon()
        };
        let Palette {
            rest,
            hovered,
            pressed,
            selected,
        } = self.palette(cx);
        let disabled = self.is_disabled();
        let interactive = !disabled && !self.selected;
        let (same_edge, clear) = (rest.border == rest.bg, gpui::transparent_black());
        let (focus_edge, ring) = if self.variant == ButtonVariant::Destructive {
            (
                theme.destructive.opacity(0.4),
                theme.destructive.opacity(if theme.is_dark() { 0.4 } else { 0.2 }),
            )
        } else {
            (theme.ring, theme.ring.opacity(0.5))
        };
        let halo = crate::style::halo_with_color(theme, ring);
        let radius = theme.radius();
        let corner = match self.size {
            Size::XSmall | Size::Small => radius.md,
            _ => radius.lg,
        };
        let loading = self.loading;
        let icon = if loading {
            Some(Spinner::new().with_size(icon_size).into_any_element())
        } else {
            self.icon.map(|i| i.with_size(icon_size).into_any_element())
        };
        let left = if icon.is_some() { icon_pad } else { pad };
        let right = if self.dropdown_caret { icon_pad } else { pad };
        let caret_color = rest.fg.opacity(0.75);
        // Icon-only buttons fall back to the tooltip when no accessible name was supplied.
        let name = self
            .a11y_name
            .or_else(|| self.label.clone())
            .or_else(|| self.tooltip.clone());
        let mut base = self.base;
        if let Some(name) = name {
            base = base.accessibility_label(name);
        }
        let page = std::mem::take(base.style());
        let mut button = base
            .disabled(disabled)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(self.size.control_gap(theme))
            .when(!bare, |b| {
                b.h(height)
                    .rounded(corner)
                    .border_1()
                    .map(|b| if alone { b.w(height) } else { b.pl(left).pr(right) })
            })
            .when(self.compact, |b| b.px(theme.space().xs))
            .text_size(control.text_size())
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.25))
            .whitespace_nowrap()
            .cursor_pointer()
            .bg(rest.bg)
            .border_color(rest.border)
            .text_color(rest.fg)
            .when(interactive, |b| {
                b.hover(move |s| {
                    let s = s.bg(hovered.bg).border_color(hovered.border).text_color(hovered.fg);
                    if bare { s.underline() } else { s }
                })
                .active(move |s| s.bg(pressed.bg).border_color(pressed.border).text_color(pressed.fg))
            })
            .when(self.selected, |b| b.bg(selected.bg).border_color(selected.border))
            .when(disabled, |b| {
                // Do not double-paint a faded fill along a matching border.
                b.opacity(if loading { 0.8 } else { theme.tokens().disabled_opacity })
                    .cursor_default()
                    .when(same_edge, |b| b.border_color(clear))
            });
        button.style().refine(&page);
        let button = button
            .when(!disabled, |b| {
                b.focus_visible(move |s| s.border_color(focus_edge).shadow(vec![halo]))
            })
            // Pointer presses leave focus in the field being edited.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .when_some(self.tooltip, |b, t| {
                b.tooltip_with_key(t.clone(), move |window, cx| Tooltip::new(t.clone()).build(window, cx))
            })
            .children(icon)
            .when_some(self.label, |b, label| {
                b.child(div().min_w_0().overflow_hidden().text_ellipsis().child(label))
            })
            .children(self.children)
            .when(self.dropdown_caret, |b| {
                b.child(
                    Icon::new(IconName::ChevronDown)
                        .with_size(icon_size)
                        .text_color(caret_color),
                )
            });
        RenderOnce::render(button, window, cx)
    }
}
