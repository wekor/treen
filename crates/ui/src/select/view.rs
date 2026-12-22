//! Trigger, menu placement and option rendering.

use super::{Select, SelectState, SelectableItem};
use crate::field::{control_name, picker_with_state};
use crate::style::{BORDER_WIDTH, inline_gap, menu_shadow};
use crate::{ActiveTheme as _, Icon, IconName, InputState, Sizable, Size, inline_search, tr};
use crate::{layout::measure_bounds, overlay::popup};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

const MIN_MENU_WIDTH: Pixels = px(144.);

impl<T: SelectableItem> SelectState<T> {
    /// Fall back to the full text label if any item lacks custom content.
    fn selected_content(&self, cx: &App) -> Option<AnyElement> {
        let n = self.selected_indices.len() + self.retained.len();
        if n == 0 {
            return None;
        }
        let rendered_values = self
            .selected_items()
            .map(|item| item.render_value(cx))
            .collect::<Option<Vec<_>>>()?;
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
    pub(super) fn selected_label(&self) -> Option<SharedString> {
        let mut labels = self.selected_items().map(SelectableItem::label);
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
        let state = self.state.clone();
        let s = state.read(cx);
        if s.searchable && s.search_input.is_none() {
            let search_hint = self
                .search_placeholder
                .clone()
                .unwrap_or_else(|| tr("common.search").into());
            state.update(cx, |s, cx| s.ensure_search(search_hint, window, cx));
        }
        if self.disabled && state.read(cx).open {
            state.update(cx, |s, cx| s.close_menu(window, cx));
        }
        let s = state.read(cx);
        let open = s.open;
        let focused = !self.disabled && (open || s.focus.is_focused(window));
        let selected_label = s.selected_label();
        let selected_content = s.selected_content(cx);
        let muted = cx.theme().muted_foreground;
        let id = state.entity_id();
        let focus = s.focus.clone();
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

        let mut root = treen_base::combo_box(
            ("select", id),
            &focus,
            open,
            self.disabled,
            move |action, window, cx| state.update(cx, |s, cx| s.command(action, window, cx)),
        )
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
    fn option(state: &Entity<SelectState<T>>, s: &SelectState<T>, ix: usize, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let revision = s.revision;
        let item = &s.items[ix];
        let label = item.label();
        let selected = s.selected_indices.binary_search(&ix).is_ok();
        let highlighted = s.highlighted_index == Some(ix);
        let (move_state, click_state) = (state.clone(), state.clone());
        div()
            .id(("select-item", ix))
            .role(Role::ListBoxOption)
            .w_full()
            .aria_label(label.clone())
            .aria_selected(selected)
            .when(highlighted, |d| d.aria_active_descendant())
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
            .on_mouse_move(move |_, _, cx| {
                move_state.update(cx, |s, cx| {
                    if s.open && s.revision == revision && s.highlighted_index != Some(ix) {
                        s.typeahead.clear();
                        s.highlighted_index = Some(ix);
                        cx.notify();
                    }
                })
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                click_state.update(cx, |s, cx| s.pick(ix, revision, window, cx));
            })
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
        let search_height = if s.searchable {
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
        let id = state.entity_id();
        let count = s.filtered_indices.len();
        let empty = count == 0;
        let list_state = state.clone();
        let rows = s
            .list
            .render(("select-items", id), count, move |row, _, cx| {
                let s = list_state.read(cx);
                let Some(&ix) = s.filtered_indices.get(row) else {
                    return div().into_any_element();
                };
                Self::option(&list_state, s, ix, cx)
            })
            .w_full()
            .h((Size::Small.control_height(theme) * count as f32)
                .min(menu_max_height)
                .min(available));
        let search_input = s.search_input.as_ref().map(|(i, _)| i.clone());
        div()
            .id(("select-menu", id))
            .role(Role::ListBox)
            .occlude()
            .track_focus(&s.menu_focus)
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
            .when(!s.searchable, |menu| {
                let state = state.clone();
                menu.on_key_down(move |event, window, cx| state.update(cx, |s, cx| s.type_to_select(event, window, cx)))
            })
            .when_some(search_input.clone(), |menu, input| {
                picker_keys(menu, input, {
                    let state = state.clone();
                    move |action, window, cx| state.update(cx, |s, cx| s.command(action, window, cx))
                })
            })
            .child(treen_base::dismiss_on_outside_press(None, {
                let state = state.clone();
                move |window, cx| state.update(cx, |s, cx| s.close_menu(window, cx))
            }))
            .children(search_input.map(|input| {
                div()
                    .mb(theme.space().xs)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(crate::field::outside_field(inline_search(&input)))
            }))
            .when(!empty, |d| d.child(rows))
            .when(empty, |d| {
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

/// Adapt only the text editor's navigation actions. Leave candidate selection and
/// composition to the IME, and Home, End and spaces to the editor.
fn picker_keys(
    menu: Stateful<Div>,
    input: Entity<InputState>,
    handle: impl Fn(treen_base::PopupAction, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    use treen_base::input::Navigation;
    use treen_base::{PopupAction, Step};
    menu.capture_action(move |key: &Navigation, window, cx| {
        if input.read(cx).is_composing() {
            return;
        }
        let action = match key {
            Navigation::Up => PopupAction::Move(Step::Previous),
            Navigation::Down => PopupAction::Move(Step::Next),
            Navigation::Enter { .. } => PopupAction::Confirm,
            Navigation::Escape => PopupAction::Dismiss,
        };
        handle(action, window, cx);
        cx.stop_propagation();
    })
}
