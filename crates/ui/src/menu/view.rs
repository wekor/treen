use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::LayoutDirection;
use treen_theme::StatusColor;

use super::{
    PopupMenu, PopupMenuEntry, PopupMenuItem, Row,
    item::{Command, Label},
};
use crate::{ActiveTheme as _, Icon, IconName, ScrollableElement as _, overlay::popup};

impl PopupMenuItem {
    fn shortcut(&self, target: Option<&FocusHandle>, window: &Window, cx: &App) -> Option<SharedString> {
        let Command::Action(action) = self.command.as_ref()? else {
            return None;
        };
        crate::Kbd::shortcut_for(action.as_ref(), target?, window, cx)
    }
}

impl PopupMenu {
    fn rows(&self, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme();
        let disabled_opacity = t.tokens().disabled_opacity;
        let space = t.space();
        let icon_size = t.icon().i16;
        let gap = space.s6;
        let radius = t.radius();
        let (destructive, destructive_bg) = (
            t.status(StatusColor::Destructive).text,
            t.status(StatusColor::Destructive).soft,
        );
        let (muted, accent, accent_fg, border) = (t.muted_foreground, t.accent, t.accent_foreground, t.border);
        let arrow = if LayoutDirection::global(cx).is_rtl() {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        };
        let accessible = window.is_a11y_active();
        let state = self.state();
        let level = &state.levels()[depth];
        let target = state.target();
        let mut rows: Vec<AnyElement> = Vec::with_capacity(level.panel.entries.len());
        for (ix, entry) in level.panel.entries.iter().enumerate() {
            let Row::Entry(entry) = entry else {
                rows.push(
                    div()
                        .py(space.s4)
                        .child(div().h(crate::style::BORDER_WIDTH).bg(border))
                        .into_any_element(),
                );
                continue;
            };
            let (item, fg, shortcut, is_submenu) = match entry {
                PopupMenuEntry::Item(item) => (
                    &item.content,
                    item.destructive.then_some(destructive),
                    item.shortcut(target.as_ref(), window, cx),
                    false,
                ),
                PopupMenuEntry::Sub(sub) => (&sub.content, None, None, true),
            };
            let expanded = level.open == Some(ix);
            let highlighted = expanded || level.selected == Some(ix);
            let icon = |icon: Icon| {
                div()
                    .flex_none()
                    .text_size(icon_size)
                    .text_color(fg.unwrap_or(if highlighted { accent_fg } else { muted }))
                    .child(icon)
            };
            let label = match &item.label {
                Label::Text(text) => text.clone().into_any_element(),
                Label::Element(draw) => draw(window, cx),
            };
            let row = div()
                .flex()
                .items_center()
                .gap(gap)
                .px(gap)
                .py(space.s4)
                .line_height(rems(1.25))
                .rounded(radius.r8)
                .whitespace_nowrap()
                .when_some(fg, |d, c| d.text_color(c))
                .when(highlighted, |d| match fg {
                    Some(_) => d.bg(destructive_bg),
                    None => d.bg(accent).text_color(accent_fg),
                })
                .when(item.disabled, |d| d.opacity(disabled_opacity))
                .children(item.icon.clone().map(icon))
                .child(label)
                .when_some(shortcut.clone(), |d, label| {
                    d.child(
                        crate::Kbd::hint(&label)
                            .ml_auto()
                            .pl(gap)
                            .when(!highlighted, |d| d.text_color(muted)),
                    )
                })
                .when(is_submenu, |d| d.child(icon(Icon::new(arrow)).ml_auto().pl(gap)));

            // Simple rows share the panel's pointer handlers. Custom content
            // always needs a stable identity scope for its own controls.
            let row = if accessible {
                row.id(("menu-item", ix))
                    .role(Role::MenuItem)
                    .when_some(item.accessible_name(), |d, label| d.aria_label(label.clone()))
                    .when_some(shortcut, |d, label| d.aria_keyshortcuts(label))
                    .when(is_submenu, |d| d.aria_expanded(expanded))
                    .when(depth == state.active_depth() && level.selected == Some(ix), |d| {
                        d.aria_active_descendant()
                    })
                    .when(item.disabled, |d| {
                        d.a11y_synthetic_children(|t| t.parent_node().set_disabled())
                    })
                    .when(!item.disabled, |d| {
                        let activate = cx.processor(move |this, (), window, cx| {
                            let effect = this.state().activate(depth, ix, true);
                            this.apply(effect, None, window, cx)
                        });
                        d.on_a11y_action(AccessibleAction::Click, move |_, window, cx| activate((), window, cx))
                    })
                    .into_any_element()
            } else if matches!(item.label, Label::Element(_)) {
                row.id(("menu-item", ix)).into_any_element()
            } else {
                row.into_any_element()
            };
            rows.push(row);
        }
        rows
    }

    pub(super) fn panel(
        &self,
        depth: usize,
        surface: Stateful<Div>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let rows = self.rows(depth, window, cx);
        let t = cx.theme();
        let level = &self.state().levels()[depth];
        let padding = t.space().s4;
        let available = (window.viewport_size().height - (padding + t.space().s8) * 2.).max(px(0.));
        let height = level.panel.max_h.unwrap_or(available).min(available);
        let items = div()
            .id("popup-menu-items")
            .max_h(height)
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&level.scroll)
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                let effect = this.state_mut().hover(depth, event.position, padding);
                this.apply(effect, None, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, _| {
                    this.state_mut().press(depth, event.position);
                }),
            )
            .on_click(cx.listener(move |this, event, window, cx| {
                let effect = this.state_mut().click(depth, event);
                this.apply(effect, Some(event), window, cx)
            }))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |this, over: &bool, _, _| {
                if !*over {
                    this.state_mut().leave_panel(depth);
                }
            }))
            .children(rows);
        let surface = if depth == 0 {
            surface.shadow_md()
        } else {
            surface.shadow_lg()
        };
        popup::surface(surface, cx)
            .min_w(self.minimum_width(depth, window))
            .p(padding)
            .text_sm()
            .child(div().relative().child(items).vertical_scrollbar(&level.scroll))
    }

    /// All panels are siblings in the root overlay, outside the scrolling rows.
    /// Keeping them in one prepaint pass preserves the focused accessibility
    /// ancestor and avoids consuming a GPUI deferred draw for each level.
    fn submenus(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let levels = self.state().levels();
        let mut panels = Vec::with_capacity(levels.len() - 1);
        for (parent_depth, parent) in levels[..levels.len() - 1].iter().enumerate() {
            let depth = parent_depth + 1;
            let ix = parent.open.expect("a submenu has a trigger");
            let name = parent
                .panel
                .submenu(ix)
                .and_then(|submenu| submenu.content.accessible_name());
            let surface = div()
                .id(("submenu", depth))
                .role(Role::Menu)
                .occlude()
                .when_some(name, |d, label| d.aria_label(label.clone()));
            let panel = self.panel(depth, surface, window, cx);
            let animated = div().id(("submenu-level", depth)).child(panel.with_animation(
                ("submenu-of", ix),
                Animation::new(cx.theme().motion_tokens().duration_popup),
                crate::animation::fade_slide(Pixels::ZERO),
            ));
            panels.push((parent.scroll.clone(), ix, animated.into_any_element()));
        }

        let anchor_hidden = cx.processor(|this, depth: usize, _, cx| {
            this.state_mut().anchor_hidden(depth);
            cx.notify();
        });
        canvas(
            move |_, window, cx| {
                let mut visible = Vec::with_capacity(panels.len());
                for (depth, (scroll, ix, panel)) in panels.into_iter().enumerate() {
                    // Each prepaint lays out the trigger of the next panel, including
                    // keyboard scrolling in the current frame.
                    let row = scroll.bounds_for_item(ix).map(|row| row + scroll.offset());
                    let Some(row) = row.filter(|row| scroll.bounds().intersects(row)) else {
                        anchor_hidden(depth, window, cx);
                        break;
                    };
                    visible.push(popup::prepaint_submenu(row, panel, window, cx));
                }
                visible
            },
            |_, panels, window, cx| {
                for mut panel in panels {
                    panel.paint(window, cx);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

impl Render for PopupMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = treen_base::menu("popup-menu", self.state().focus(), cx.listener(Self::command))
            .on_action(cx.listener(Self::arrow))
            .on_key_down(cx.listener(Self::type_to_select));
        self.panel(0, surface, window, cx)
            .when(self.state().levels().len() > 1, |d| d.child(self.submenus(window, cx)))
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
