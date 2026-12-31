use super::*;
use crate::{PopupAction, Step};

/// Inherit the font and foreground from the parent. Supply the three editor-specific colors.
#[derive(Clone, Copy, Debug)]
pub struct EditorStyle {
    /// Empty-field hint.
    pub placeholder: Hsla,
    /// Active selection background.
    pub selection: Hsla,
    /// Insertion point and composition underline.
    pub caret: Hsla,
}

// Resolve the line height under the field's text style. The surrounding page may use a different font size.
#[derive(IntoElement)]
struct Rows {
    surface: Canvas<()>,
    count: usize,
}

impl RenderOnce for Rows {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.surface.h(window.line_height() * self.count)
    }
}

impl InputState {
    pub(crate) fn in_combo_box(mut self) -> Self {
        self.in_combo_box = true;
        self
    }

    /// GPUI only reports active descendants below the node that holds keyboard focus.
    /// Keep the native input handler on the editor canvas for accurate text bounds.
    pub(crate) fn combo_box_root(
        state: &Entity<Self>,
        root: Stateful<Div>,
        cx: &App,
        handle: impl Fn(PopupAction, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let field = state.read(cx);
        let root = root
            .track_focus(&field.focus)
            .role(Role::EditableComboBox)
            .aria_label(field.placeholder.clone())
            .aria_placeholder(field.placeholder.clone())
            .aria_value(field.value());
        let input = state.clone();
        keys::attach(root, state).capture_action(move |key: &Navigation, window, cx| {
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
        })
    }
}

/// Attach the platform input handler, keyboard and pointer bindings to one field.
/// Use [Role::SpinButton] for a centered numeric editor with step actions.
pub fn editor<const MULTI: bool>(
    state: &Entity<TextState<MULTI>>,
    role: Role,
    label: Option<SharedString>,
    options: impl Into<crate::ControlState>,
    colors: EditorStyle,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let options = options.into();
    let crate::ControlState {
        disabled, read_only, ..
    } = options;
    let field = state.read(cx);
    let numeric = role == Role::SpinButton && !MULTI && !field.sensitive;
    if field.disabled != disabled || field.read_only != read_only || field.numeric != numeric {
        state.update(cx, |s, cx| {
            s.numeric = numeric;
            s.disabled = disabled;
            s.read_only = read_only;
            if !s.is_editable() {
                s.dragging = false;
                if s.is_composing() {
                    s.buffer.cancel();
                    s.layout = None;
                    window.notify_text_input_changed(&s.focus);
                }
            }
            if disabled && s.focus.is_focused(window) {
                window.blur(cx);
            }
        });
    }

    let field = state.read(cx);
    let focus = field.focus.clone();
    let hint = field.placeholder.clone();
    let view = state.clone();
    let surface = canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            if !disabled && focus.is_focused(window) {
                window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
            } else if bounds.intersect(&window.content_mask().bounds).is_empty() {
                // Only a focused editor needs fresh IME geometry while fully clipped.
                return;
            }
            view.update(cx, |s, cx| s.paint(bounds, colors, window, cx));
        },
    )
    .size_full();
    let mut root = div().id(("editor", state.entity_id())).w_full().overflow_hidden();
    root = if MULTI {
        root.child(Rows {
            surface,
            count: field.rows,
        })
    } else {
        root.h_full().child(surface)
    };
    if field.in_combo_box {
        return if disabled {
            root
        } else {
            pointer_handlers(root.cursor_text(), state)
        };
    }
    root = root
        .role(if field.sensitive { Role::PasswordInput } else { role })
        .aria_label(label.unwrap_or_else(|| hint.clone()))
        .aria_placeholder(hint);
    if !field.sensitive {
        root = root.aria_value(field.value());
    }
    let number = field.number;
    let value = numeric.then(|| Number::parse(field.buffer.committed())).flatten();
    root = root.a11y_synthetic_children(move |tree| {
        let node = tree.parent_node();
        options.apply(node);
        if numeric {
            if let Some(n) = value {
                node.set_numeric_value(n);
            }
            if let Some(n) = number.min {
                node.set_min_numeric_value(n);
            }
            if let Some(n) = number.max {
                node.set_max_numeric_value(n);
            }
            node.set_numeric_value_step(number.step);
        }
    });
    if numeric && field.is_editable() {
        for (action, spin) in [
            (AccessibleAction::Increment, Spin::Increase),
            (AccessibleAction::Decrement, Spin::Decrease),
        ] {
            let state = state.clone();
            root = root.on_a11y_action(action, move |_, window, cx| {
                state.update(cx, |s, cx| s.spin(spin, window, cx))
            });
        }
    }
    if disabled {
        return root;
    }

    root = keys::attach(root.track_focus(&field.focus).cursor_text(), state);
    if MULTI {
        let scroll = state.clone();
        root = root.on_scroll(move |event, _, cx| {
            scroll.update(cx, |s, cx| {
                if s.layout.as_mut().is_some_and(|l| l.scroll(event)) {
                    cx.notify();
                    cx.stop_propagation();
                }
            })
        });
    }
    pointer_handlers(root, state)
}

fn pointer_handlers<const MULTI: bool>(root: Stateful<Div>, state: &Entity<TextState<MULTI>>) -> Stateful<Div> {
    let press = state.clone();
    let drag = state.clone();
    let release = state.clone();
    let outside = state.clone();
    root.on_mouse_down(MouseButton::Left, move |event, window, cx| {
        press.update(cx, |s, cx| {
            s.focus(window, cx);
            if s.is_editable() {
                window.request_virtual_keyboard();
            }
            s.commit_mark(window, cx);
            s.pointer(event.position, event.modifiers.shift, event.click_count, window, cx);
            s.dragging = event.click_count == 1;
        });
        window.prevent_default();
    })
    .on_mouse_move(move |event, window, cx| {
        if event.pressed_button == Some(MouseButton::Left) && drag.read(cx).dragging {
            drag.update(cx, |s, cx| s.pointer(event.position, true, 1, window, cx));
        }
    })
    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
        release.update(cx, |s, _| s.dragging = false)
    })
    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
        outside.update(cx, |s, _| s.dragging = false)
    })
}

impl<const MULTI: bool> TextState<MULTI> {
    fn pointer(
        &mut self,
        point: Point<Pixels>,
        extend: bool,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(layout) = &self.layout else { return };
        let doc = &self.buffer.current;
        // A double-click targets the glyph under the pointer, even past its midpoint.
        let head = doc.text.floor_char_boundary(layout.index_at(point, clicks != 2));
        let selection = match clicks {
            2 if !self.sensitive => doc.word_at(head),
            2.. => doc.line_at(head),
            _ if extend => Selection {
                anchor: doc.selection.anchor,
                head,
            },
            _ => Selection::at(head),
        };
        self.select(selection, window, cx);
    }
}
