use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_theme::StatusColor;

use super::{Command, Entry, PopupMenu};
use crate::{ActiveTheme as _, ScrollableElement as _, Size, style::inline_gap};

impl Render for PopupMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let gap = inline_gap(t);
        let disabled_opacity = t.tokens().disabled_opacity;
        let space = t.space();
        let radius = t.radius();
        let (destructive, destructive_bg) = (
            t.status(StatusColor::Destructive).text,
            t.status(StatusColor::Destructive).soft,
        );
        let (muted, accent, accent_fg, border) = (t.muted_foreground, t.accent, t.accent_foreground, t.border);
        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.entries.len());
        let target = self.restore.as_ref().and_then(WeakFocusHandle::upgrade);
        for (ix, entry) in self.entries.iter().enumerate() {
            let row = match entry {
                Entry::Separator => div()
                    .my(space.xs)
                    .mx(-space.xs)
                    .h(crate::style::BORDER_WIDTH)
                    .bg(border)
                    .into_any_element(),
                Entry::Item(item) => {
                    let on = self.hovered == Some(ix);
                    let can = !item.disabled;
                    let fg = item.destructive.then_some(destructive);
                    let own = item.element.clone().map(|f| f(window, cx));
                    let shortcut = match (&item.command, &target) {
                        (Some(Command::Action(action)), Some(focus)) => {
                            crate::Kbd::shortcut_for(action.as_ref(), focus, window, cx)
                        }
                        _ => None,
                    };
                    div()
                        .id(("menu-item", ix))
                        .role(Role::MenuItem)
                        .when_some(item.name.as_ref().or(item.label.as_ref()), |d, label| {
                            d.aria_label(label.clone())
                        })
                        .when(on, |d| d.aria_active_descendant())
                        .flex()
                        .items_center()
                        .gap(gap)
                        .px(gap)
                        .py(space.xs)
                        .line_height(rems(1.25))
                        .rounded(radius.sm)
                        .whitespace_nowrap()
                        .when_some(fg, |d, c| d.text_color(c))
                        .when(on, |d| match fg {
                            Some(_) => d.bg(destructive_bg),
                            None => d.bg(accent).text_color(accent_fg),
                        })
                        .when(!can, |d| {
                            d.opacity(disabled_opacity)
                                .a11y_synthetic_children(|t| t.parent_node().set_disabled())
                        })
                        .when(can, |d| {
                            d.cursor_pointer()
                                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                    if this.hovered != Some(ix) {
                                        this.typeahead.clear();
                                        this.hovered = Some(ix);
                                        cx.notify();
                                    }
                                }))
                                .on_click(cx.listener(move |this, e, window, cx| this.run(ix, e, window, cx)))
                        })
                        .children(
                            // Use the item color for destructive icons and a muted color otherwise.
                            item.icon.clone().map(|i| {
                                div()
                                    .flex_none()
                                    .text_size(Size::Medium.icon_length())
                                    .text_color(fg.unwrap_or(muted))
                                    .child(i)
                            }),
                        )
                        .when(own.is_none(), |d| d.children(item.label.clone()))
                        .children(own)
                        .when_some(shortcut, |d, label| {
                            d.aria_keyshortcuts(label.clone())
                                .child(div().ml_auto().pl(gap).text_xs().child(label))
                        })
                        .into_any_element()
                }
            };
            rows.push(row);
        }
        let t = cx.theme();
        treen_base::menu("popup-menu", &self.focus, cx.listener(Self::command))
            .on_key_down(cx.listener(Self::type_to_select))
            .min_w(self.min_w)
            .p(space.xs)
            .rounded(radius.md)
            .bg(t.popover)
            .text_color(t.popover_foreground)
            .text_sm()
            .shadow(crate::surface_shadow(cx))
            .map(|d| match self.max_h {
                Some(h) => d.child(
                    div()
                        .relative()
                        .child(
                            div()
                                .id("popup-menu-items")
                                .max_h(h)
                                .overflow_y_scroll()
                                .restrict_scroll_to_axis()
                                .track_scroll(&self.scroll)
                                .children(rows),
                        )
                        .vertical_scrollbar(&self.scroll),
                ),
                None => d.children(rows),
            })
    }
}

pub(super) fn coming_in(menu: Entity<PopupMenu>, id: impl Into<ElementId>, travel: Pixels, cx: &App) -> AnyElement {
    div()
        .child(menu)
        .with_animation(
            id,
            Animation::new(cx.theme().motion_tokens().duration_popup),
            crate::animation::fade_slide(travel),
        )
        .into_any_element()
}
