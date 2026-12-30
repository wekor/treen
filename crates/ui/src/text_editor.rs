//! GPUI editor and clipboard menu shared by the three text fields.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::input::{self, ClipboardAction, EditorStyle, TextState};

use crate::menu::{MenuOrigin, PopupMenu, PopupMenuItem, ShowContextMenu, open_context_menu_for};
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
    let field = input::editor(state, role, label, options, colors, window, cx);
    crate::field::describe(field).when(!options.disabled, |field| {
        let state = state.clone();
        field.on_action(move |_: &ShowContextMenu, window, cx| {
            let editor = state.read(cx);
            if !editor.is_composing()
                && let Some(at) = editor.context_menu_position()
            {
                field_menu(&state, MenuOrigin::Keyboard(at), window, cx);
            }
        })
    })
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
                field_menu(&menu, MenuOrigin::Pointer(e.position), window, cx);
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

fn field_menu<const MULTI: bool>(
    state: &Entity<TextState<MULTI>>,
    origin: MenuOrigin,
    window: &mut Window,
    cx: &mut App,
) {
    let menu = PopupMenu::build(window, cx, |menu, _, cx| {
        let field = state.read(cx);
        let item = |key, action| {
            PopupMenuItem::new(tr(key))
                .disabled(!field.can_perform(action))
                .action(action)
        };
        menu.item(item("common.cut", ClipboardAction::Cut))
            .item(item("common.copy", ClipboardAction::Copy))
            .item(item("common.paste", ClipboardAction::Paste))
            .separator()
            .item(item("common.select_all", ClipboardAction::SelectAll))
    });
    open_context_menu_for(origin, menu, None, window, cx);
}
