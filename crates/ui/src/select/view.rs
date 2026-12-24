//! Trigger, menu placement and option rendering.

use super::{Select, SelectState, SelectableItem};
use crate::field::{control_name, picker_with_state};
use crate::style::{BORDER_WIDTH, inline_gap, menu_shadow};
use crate::{ActiveTheme as _, Icon, IconName, Sizable, Size, inline_search, tr};
use crate::{layout::measure_bounds, overlay::popup};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::select::{self, OptionRow};

const MIN_MENU_WIDTH: Pixels = px(144.);

impl<T: SelectableItem> Select<T> {
    /// Fall back to the full text label if any item lacks custom content.
    fn selected_content(state: &SelectState<T>, cx: &App) -> Option<AnyElement> {
        let rendered_values = state
            .selected_items()
            .map(|item| item.render_value(cx))
            .collect::<Option<Vec<_>>>()?;
        let n = rendered_values.len();
        if n == 0 {
            return None;
        }
        let row = div().flex().items_center().min_w_0().overflow_hidden().children(
            rendered_values.into_iter().enumerate().map(|(k, e)| {
                div()
                    .id(("selected-value", k))
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(e)
                    .when(k + 1 < n, |d| d.child(", "))
            }),
        );
        Some(row.into_any_element())
    }

    /// Screen readers need text even when the trigger displays custom elements.
    pub(super) fn selected_label(state: &SelectState<T>) -> Option<SharedString> {
        let mut labels = state.selected_items().map(SelectableItem::label);
        let first = labels.next()?;
        let Some(second) = labels.next() else {
            return Some(first);
        };
        let mut text = format!("{first}, {second}");
        for label in labels {
            text.push_str(", ");
            text.push_str(&label);
        }
        Some(text.into())
    }
}

impl<T: SelectableItem> RenderOnce for Select<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        SelectState::prepare(
            &state,
            self.disabled,
            || self.search_placeholder.unwrap_or_else(|| tr("common.search").into()),
            window,
            cx,
        );
        let s = state.read(cx);
        let open = s.is_open();
        let focus = s.focus_handle(cx);
        let focused = !self.disabled && (open || focus.is_focused(window));
        let selected_label = Self::selected_label(s);
        let selected_content = Self::selected_content(s, cx);
        let muted = cx.theme().muted_foreground;
        let id = state.entity_id();
        if !self.disabled {
            crate::field::register_focus(&focus);
        }

        let options = crate::field::control_state(self.invalid, self.disabled, false);
        let trigger = picker_with_state(("select-trigger", id), self.size, focused, options, cx)
            .when(open, |d| {
                let state = state.clone();
                d.child(measure_bounds(move |bounds, window, cx| {
                    let space = cx.theme().space();
                    let menu = Self::menu(state, bounds, self.menu_width, self.menu_max_height, window, cx);
                    let content = menu.with_animation(
                        ("select-menu-in", id),
                        Animation::new(cx.theme().motion_tokens().duration_fade).with_easing(ease_out_quint()),
                        crate::animation::fade_slide(-space.sm),
                    );
                    popup::show(bounds, Anchor::TopLeft, space.xs, content, window, cx);
                }))
            })
            .when(!self.disabled && !open, |d| {
                let state = state.clone();
                d.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    state.update(cx, |s, cx| s.open_menu(window, cx));
                })
            })
            .child(div().flex_1().min_w_0().truncate().map(|d| {
                match (selected_content, &selected_label, &self.placeholder) {
                    (Some(e), _, _) => d.child(e),
                    (None, Some(t), _) => d.child(t.clone()),
                    (None, None, Some(p)) => d.text_color(muted).child(p.clone()),
                    (None, None, None) => d,
                }
            }))
            .child(
                Icon::new(IconName::ChevronDown)
                    .with_size(self.size.control_icon())
                    .text_color(muted)
                    .opacity(0.5),
            );

        let mut root = select::trigger(&state, self.disabled, crate::surface::traverse, cx)
            .map(|root| crate::field::feedback(root, options))
            .when_some(self.label.or_else(control_name).or(self.placeholder), |d, name| {
                d.aria_label(name)
            })
            .when_some(selected_label, |d, value| d.aria_value(value))
            .relative()
            .w_full()
            .rounded(self.size.control_radius(cx.theme()))
            .bg(cx.theme().background);
        root.style().refine(&self.style);
        root.child(treen_base::control_root(trigger, self.disabled))
    }
}

impl<T: SelectableItem> Select<T> {
    fn option(row: OptionRow<'_, T>, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let OptionRow {
            root,
            item,
            label,
            selected,
            highlighted,
        } = row;
        root.w_full()
            .relative()
            .flex()
            .items_center()
            .h(Size::Small.control_height(theme))
            .pl(inline_gap(theme))
            .pr(theme.space().xxl)
            .rounded(theme.radius().sm)
            .text_size(Size::Small.control_text_size(theme))
            .cursor_pointer()
            .when(highlighted, |d| d.bg(theme.accent).text_color(theme.accent_foreground))
            .child(match item.render_item(cx) {
                Some(row) => div().flex_1().min_w_0().child(row),
                None => div().flex_1().min_w_0().truncate().child(label),
            })
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .right(theme.space().sm)
                        .child(Icon::new(IconName::Check).with_size(Size::Medium)),
                )
            })
            .into_any_element()
    }

    fn menu(
        state: Entity<SelectState<T>>,
        trigger: Bounds<Pixels>,
        menu_width: Option<Pixels>,
        menu_max_height: Pixels,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let s = state.read(cx);
        let room = window.viewport_size();
        let width = menu_width
            .unwrap_or(trigger.size.width)
            .max(MIN_MENU_WIDTH)
            .min((room.width - theme.space().lg).max(px(1.)));
        let search_height = if s.search_input().is_some() {
            Size::Medium.control_height(theme) + theme.space().xs
        } else {
            px(0.)
        };
        let available = (trigger.top().max(room.height - trigger.bottom())
            - theme.space().sm
            - theme.space().xs * 3.
            - BORDER_WIDTH * 2.
            - search_height)
            .max(Size::Small.control_height(theme));
        let count = s.filtered_indices().len();
        let rows = select::options(&state, cx, Self::option)
            .w_full()
            .h((Size::Small.control_height(theme) * count as f32)
                .min(menu_max_height)
                .min(available));
        select::listbox(&state, cx)
            .w(width)
            .flex()
            .flex_col()
            .p(theme.space().xs)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border(BORDER_WIDTH)
            .border_color(theme.border)
            .rounded(theme.radius().md)
            .shadow(menu_shadow(cx).into())
            .children(s.search_input().map(|input| {
                div()
                    .mb(theme.space().xs)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(crate::field::outside_field(inline_search(input)))
            }))
            .when(count != 0, |d| d.child(rows))
            .when(count == 0, |d| {
                d.child(
                    div()
                        .py(theme.space().md)
                        .text_center()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(tr("common.no_match")),
                )
            })
    }
}
