//! Single-line layout, prefix, suffix and end actions.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::Pressable;

use super::Input;
use crate::text_editor::{editor, frame};
use crate::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, tr};

/// A mark at the end of a field (the ×, the eye): an icon, muted, darker when hovered.
fn end_mark(id: &'static str, icon: IconName, name: &'static str, size: Size, cx: &App) -> Pressable {
    let theme = cx.theme();
    Pressable::new(id)
        .flex()
        .flex_none()
        .rounded(theme.radius().r6)
        .cursor_pointer()
        .focus_visible(|s| s.shadow(crate::focus_ring(cx)))
        .text_color(theme.muted_foreground)
        .hover(|s| s.text_color(theme.foreground))
        .accessibility_label(name)
        .child(Icon::new(icon).with_size(size.control_icon()))
}

impl RenderOnce for Input {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let disabled = self.disabled;
        let options = crate::field::control_state(self.invalid, self.disabled, self.read_only);
        let field = editor(&state, options, Role::TextInput, self.label, window, cx);
        let read = state.read(cx);
        let focused = !disabled && read.focus_handle(cx).is_focused(window);
        let masked = read.is_masked();
        let clear = self.cleanable && read.is_editable() && !read.value().is_empty();
        let toggle = self.mask_toggle && !disabled;
        let has_end = clear || toggle || self.suffix.is_some();
        let inset = |has_addon| {
            if has_addon {
                self.size.icon_padding(cx.theme())
            } else {
                self.size.control_padding(cx.theme())
            }
        };

        frame(&state, ("input", state.entity_id()), self.size, options, cx)
            .flex()
            .items_center()
            .gap(self.size.icon_padding(cx.theme()))
            .h(self.size.control_height(cx.theme()))
            .pl(inset(self.prefix.is_some()))
            .pr(inset(has_end))
            .when(self.strong_border && !focused && !options.invalid, |d| {
                d.border_color(cx.theme().strong_border())
            })
            .map(crate::overrides(&self.style))
            .map(|d| crate::field::field_outline(d, focused, options, cx))
            .children(self.prefix.map(|p| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(p)
            }))
            .child(field.flex_1().min_w_0())
            .when(clear, |d| {
                let state = state.clone();
                d.child(
                    end_mark("input-clear", IconName::CircleX, tr("common.clear_text"), self.size, cx).on_click(
                        move |_, window, cx| {
                            state.update(cx, |s, cx| {
                                s.clean(window, cx);
                                s.focus(window, cx);
                            })
                        },
                    ),
                )
            })
            .when(toggle, |d| {
                let state = state.clone();
                let (icon, name) = match masked {
                    true => (IconName::Eye, tr("common.show_password")),
                    false => (IconName::EyeOff, tr("common.hide_password")),
                };
                d.child(
                    end_mark("input-mask", icon, name, self.size, cx)
                        .on_click(move |_, window, cx| state.update(cx, |s, cx| s.toggle_masked(window, cx))),
                )
            })
            .children(self.suffix.map(|s| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(s)
            }))
    }
}
