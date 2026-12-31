//! Layout, content and GPUI rendering for a button.

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use super::{Button, ButtonVariant, variant::Palette};
use crate::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, Spinner};

impl RenderOnce for Button {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Links follow the surrounding text's line height.
        let bare = matches!(self.variant, ButtonVariant::Link);
        let alone = self.label.is_none() && self.children.is_empty() && !self.dropdown_caret;
        let disabled = self.is_disabled();
        // GPUI refreshes on focus and input modality changes. Only the
        // keyboard-focused button needs the ring's style and shadow.
        let keyboard_focus = window.last_input_was_keyboard()
            && (!disabled || self.tooltip.is_some())
            && self.base.focus_handle(window, cx).is_focused(window);
        let show_ring = !disabled && keyboard_focus;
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
        let interactive = !disabled && !self.selected;
        let (same_edge, clear) = (rest.border == rest.bg, gpui::transparent_black());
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
        // Resolve the defaults on a local style. The GPUI element needs only
        // one write and caller overrides are applied last.
        let mut style = StyleRefinement::default()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(self.size.control_gap(theme))
            .text_size(control.text_size())
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.25))
            .whitespace_nowrap()
            .cursor_pointer()
            .text_color(rest.fg);
        if !bare {
            style = style.h(height).rounded(self.size.control_radius(theme)).border_1();
            style = if alone {
                style.w(height)
            } else {
                style.pl(left).pr(right)
            };
        }
        if self.compact {
            style = style.px(theme.space().s4);
        }
        let surface = if self.selected { selected } else { rest };
        style = style.bg(surface.bg).border_color(surface.border);
        if disabled {
            style = style
                .opacity(if loading { 0.8 } else { theme.tokens().disabled_opacity })
                .cursor_default();
            // Do not double-paint a faded fill along a matching border.
            if same_edge {
                style = style.border_color(clear);
            }
        }
        if self.styled {
            style.refine(base.style());
        }
        *base.style() = style;
        // GPUI tracks presses even without an active style and refreshes on
        // press. Keep caller-supplied interaction styles and standalone hosts eager.
        let entry = crate::surface::registration(window, cx);
        let needs_active = self.styled || entry.is_none_or(|entry| entry.may_be_pressed());
        let button = base
            .disabled(disabled)
            .when(interactive, |b| {
                b.hover(move |s| {
                    let s = s.bg(hovered.bg).border_color(hovered.border).text_color(hovered.fg);
                    if bare { s.underline() } else { s }
                })
                .when(needs_active, |b| {
                    b.active(move |s| s.bg(pressed.bg).border_color(pressed.border).text_color(pressed.fg))
                })
            })
            .when(show_ring, |b| {
                let (edge, ring) = if self.variant == ButtonVariant::Destructive {
                    (
                        theme.destructive.opacity(0.4),
                        theme.destructive.opacity(if theme.is_dark() { 0.4 } else { 0.2 }),
                    )
                } else {
                    (theme.ring, theme.ring.opacity(0.5))
                };
                let halo = crate::style::halo_with_color(theme, ring);
                b.focus_visible(move |s| s.border_color(edge).shadow(vec![halo]))
            })
            .when_some(self.tooltip, |b, t| {
                let hints = entry.filter(|_| !keyboard_focus).map(|entry| &entry.hints);
                crate::tooltip::attach_hint(b, t, hints)
            })
            .children(icon)
            .when_some(self.label, |b, label| b.child(crate::typography::button_label(label)))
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
