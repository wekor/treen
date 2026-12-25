//! GPUI editor and clipboard menu shared by the three text fields.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::input::{self, EditorStyle, TextState};

use crate::{ActiveTheme as _, Size, tr};

pub(super) fn editor<const MULTI: bool>(
    state: &Entity<TextState<MULTI>>,
    options: treen_base::ControlState,
    role: Role,
    label: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    if !options.disabled {
        crate::field::register_focus(&state.read(cx).focus_handle(cx));
    }
    let colors = EditorStyle {
        placeholder: cx.theme().muted_foreground,
        selection: cx.theme().primary.opacity(0.3),
        caret: cx.theme().foreground,
    };
    let label = label.or_else(crate::field::control_name);
    crate::field::describe(input::editor(state, role, label, options, colors, window, cx))
}

/// Padding and adornments focus the editor. Disabled editors have a stronger fill.
pub(super) fn frame<const MULTI: bool>(
    state: &Entity<TextState<MULTI>>,
    id: impl Into<ElementId>,
    size: Size,
    options: treen_base::ControlState,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    crate::field::field_frame(size, options, cx)
        .id(id)
        .when(options.disabled, |d| {
            d.bg(theme.input.opacity(if theme.is_dark() { 0.8 } else { 0.5 }))
        })
        .when(!options.disabled, |d| {
            let menu = state.clone();
            let state = state.clone();
            d.on_mouse_down(MouseButton::Right, move |e, window, cx| {
                menu.update(cx, |s, cx| s.focus(window, cx));
                field_menu(
                    menu.read(cx).can_copy(),
                    menu.read(cx).is_editable(),
                    e.position,
                    window,
                    cx,
                );
                cx.stop_propagation();
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !window.default_prevented() {
                    if !state.read(cx).focus_handle(cx).is_focused(window) {
                        state.update(cx, |s, cx| s.focus(window, cx));
                    }
                    window.prevent_default();
                }
            })
        })
}

/// Restore focus before dispatch so the command operates on the original selection.
fn field_menu(copyable: bool, editable: bool, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    use crate::menu::{PopupMenu, PopupMenuItem, open_context_menu};
    use treen_base::input::ClipboardAction::{self, *};
    let Some(field) = window.focused(cx) else { return };
    let item = |label: &'static str, off: bool, action: ClipboardAction| {
        let field = field.clone();
        PopupMenuItem::new(label).disabled(off).on_click(move |_, window, cx| {
            field.focus(window, cx);
            window.dispatch_action(Box::new(action), cx);
        })
    };
    let menu = PopupMenu::build(window, cx, move |menu, _, _| {
        menu.item(item(tr("common.cut"), !copyable || !editable, Cut))
            .item(item(tr("common.copy"), !copyable, Copy))
            .item(item(tr("common.paste"), !editable, Paste))
            .separator()
            .item(item(tr("common.select_all"), false, SelectAll))
    });
    open_context_menu(at, menu, window, cx);
}
