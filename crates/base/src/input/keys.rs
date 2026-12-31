use super::*;

/// Commands that a search list may intercept when no input method owns the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen_input, no_json)]
pub enum Navigation {
    /// Move to the previous row.
    Up,
    /// Move to the next row.
    Down,
    /// Confirm the current entry.
    Enter {
        /// Platform command modifier.
        secondary: bool,
        /// Shift modifier.
        shift: bool,
    },
    /// Cancel conversion or dismiss a surrounding control.
    Escape,
}

/// Commands shared by the context menu and platform keyboard shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen_input, no_json)]
pub enum ClipboardAction {
    /// Copy an unprotected selection.
    Copy,
    /// Cut an unprotected selection.
    Cut,
    /// Insert the clipboard's plain text.
    Paste,
    /// Select the entire document.
    SelectAll,
}

pub(crate) const CONTEXT: &str = "TreenInput";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Grapheme,
    Word,
    Line,
    Document,
    Row,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen_input, no_json)]
pub(super) enum Edit {
    Move { unit: Unit, forward: bool, extend: bool },
    Delete { unit: Unit, forward: bool },
    Return { secondary: bool, shift: bool },
    Cancel,
    Clipboard(ClipboardAction),
    Undo { redo: bool },
}

pub(crate) fn bind_keys(cx: &mut App) {
    use Unit::*;
    let scope = Some(CONTEXT);
    let selection = Some("TreenInput || TreenSelectableText");
    let mac = cx.platform_info().is_mac();
    let primary = |mac_key, windows_key| if mac { mac_key } else { windows_key };
    let motion = |key, unit, forward, extend| {
        let context = if extend && unit != Row { selection } else { scope };
        KeyBinding::new(key, Edit::Move { unit, forward, extend }, context)
    };
    let enter = |key, secondary, shift| KeyBinding::new(key, Navigation::Enter { secondary, shift }, scope);
    let remove = |key, unit, forward| KeyBinding::new(key, Edit::Delete { unit, forward }, scope);
    cx.bind_keys([
        enter("enter", false, false),
        enter("shift-enter", false, true),
        enter(primary("cmd-enter", "ctrl-enter"), true, false),
        KeyBinding::new("escape", Navigation::Escape, scope),
        KeyBinding::new("escape", Edit::Cancel, Some(selectable::CONTEXT)),
        KeyBinding::new("up", Navigation::Up, scope),
        KeyBinding::new("down", Navigation::Down, scope),
        KeyBinding::new(primary("cmd-c", "ctrl-c"), ClipboardAction::Copy, selection),
        KeyBinding::new(primary("cmd-x", "ctrl-x"), ClipboardAction::Cut, scope),
        KeyBinding::new(primary("cmd-v", "ctrl-v"), ClipboardAction::Paste, scope),
        KeyBinding::new(primary("cmd-a", "ctrl-a"), ClipboardAction::SelectAll, selection),
        KeyBinding::new(primary("cmd-z", "ctrl-z"), Edit::Undo { redo: false }, scope),
        KeyBinding::new(primary("cmd-shift-z", "ctrl-shift-z"), Edit::Undo { redo: true }, scope),
        motion("shift-up", Row, false, true),
        motion("shift-down", Row, true, true),
        remove("backspace", Grapheme, false),
        remove("delete", Grapheme, true),
        remove(primary("alt-backspace", "ctrl-backspace"), Word, false),
        remove(primary("alt-delete", "ctrl-delete"), Word, true),
    ]);
    for (key, shift, unit, forward) in [
        ("left", "shift-left", Grapheme, false),
        ("right", "shift-right", Grapheme, true),
        ("home", "shift-home", Line, false),
        ("end", "shift-end", Line, true),
        (
            primary("alt-left", "ctrl-left"),
            primary("alt-shift-left", "ctrl-shift-left"),
            Word,
            false,
        ),
        (
            primary("alt-right", "ctrl-right"),
            primary("alt-shift-right", "ctrl-shift-right"),
            Word,
            true,
        ),
        (
            primary("cmd-up", "ctrl-home"),
            primary("cmd-shift-up", "ctrl-shift-home"),
            Document,
            false,
        ),
        (
            primary("cmd-down", "ctrl-end"),
            primary("cmd-shift-down", "ctrl-shift-end"),
            Document,
            true,
        ),
    ] {
        cx.bind_keys([motion(key, unit, forward, false), motion(shift, unit, forward, true)]);
    }
    if mac {
        cx.bind_keys([
            motion("cmd-left", Line, false, false),
            motion("cmd-right", Line, true, false),
            motion("cmd-shift-left", Line, false, true),
            motion("cmd-shift-right", Line, true, true),
            remove("cmd-backspace", Line, false),
            remove("cmd-delete", Line, true),
        ]);
    } else {
        cx.bind_keys([KeyBinding::new("ctrl-y", Edit::Undo { redo: true }, scope)]);
    }
}

pub(super) fn attach<const MULTI: bool>(root: Stateful<Div>, state: &Entity<TextState<MULTI>>) -> Stateful<Div> {
    // This is a single static identifier, so no context string parsing is needed.
    let mut context = KeyContext::default();
    context.add(CONTEXT);
    let nav = state.clone();
    let clipboard = state.clone();
    let state = state.clone();
    root.key_context(context)
        .on_action(move |key: &Navigation, w, cx| {
            let edit = match *key {
                Navigation::Up | Navigation::Down => Edit::Move {
                    unit: Unit::Row,
                    forward: *key == Navigation::Down,
                    extend: false,
                },
                Navigation::Enter { secondary, shift } => Edit::Return { secondary, shift },
                Navigation::Escape => Edit::Cancel,
            };
            nav.update(cx, |s, cx| s.command(edit, w, cx))
        })
        .on_action(move |action: &ClipboardAction, w, cx| {
            clipboard.update(cx, |s, cx| s.command(Edit::Clipboard(*action), w, cx))
        })
        .on_action(move |edit: &Edit, w, cx| state.update(cx, |s, cx| s.command(*edit, w, cx)))
}

impl buffer::Snapshot {
    pub(super) fn target(&self, unit: Unit, forward: bool) -> usize {
        match unit {
            Unit::Grapheme | Unit::Word if forward => self.next(unit == Unit::Word),
            Unit::Grapheme | Unit::Word => self.previous(unit == Unit::Word),
            Unit::Line => {
                let line = self.line_at(self.selection.head);
                if forward { line.head } else { line.anchor }
            }
            Unit::Document | Unit::Row => {
                if forward {
                    self.text.len()
                } else {
                    0
                }
            }
        }
    }
}

impl<const MULTI: bool> TextState<MULTI> {
    /// Whether the focused editor can perform this command, independent of the menu or shortcut.
    pub fn can_perform(&self, action: ClipboardAction) -> bool {
        match action {
            ClipboardAction::Copy => self.can_copy(),
            ClipboardAction::Cut => self.is_editable() && self.can_copy(),
            ClipboardAction::Paste => self.is_editable() && !self.is_composing(),
            ClipboardAction::SelectAll => !self.disabled && !self.is_composing(),
        }
    }

    fn target(&self, unit: Unit, forward: bool) -> (usize, Option<Pixels>) {
        let doc = &self.buffer.current;
        let head = doc.selection.head;
        if MULTI && unit == Unit::Row {
            let Some(layout) = self.layout.as_ref() else {
                return (head, None);
            };
            let (dest, x) = layout.vertical(head, self.preferred_x, forward);
            return (doc.text.floor_char_boundary(dest), Some(x));
        }
        (doc.target(unit, forward), None)
    }

    fn command(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if let Edit::Clipboard(action) = edit {
            if !self.can_perform(action) {
                return;
            }
        } else if self.disabled || (self.read_only && !matches!(edit, Edit::Move { .. } | Edit::Cancel)) {
            return;
        }
        if self.is_composing() {
            if edit == Edit::Cancel {
                self.buffer.cancel();
                self.updated(false, window, cx);
            }
            return;
        }
        let doc = &self.buffer.current;
        let range = doc.selection.range();
        match edit {
            Edit::Cancel => cx.propagate(),
            Edit::Return { secondary, shift } => {
                if MULTI && !(secondary && self.submit_on_secondary_enter) {
                    self.replace(range, "\n", window, cx);
                } else {
                    cx.emit(InputEvent::PressEnter { secondary, shift });
                }
            }
            Edit::Move {
                unit: Unit::Row,
                forward,
                extend: false,
            } if self.numeric && self.is_editable() => {
                self.spin(if forward { Spin::Decrease } else { Spin::Increase }, window, cx);
            }
            Edit::Move { unit, forward, extend } => {
                let (head, x) = if unit == Unit::Grapheme && !extend && !range.is_empty() {
                    (if forward { range.end } else { range.start }, None)
                } else {
                    self.target(unit, forward)
                };
                let anchor = if extend { doc.selection.anchor } else { head };
                self.select(Selection { head, anchor }, window, cx);
                self.preferred_x = x;
            }
            Edit::Delete { unit, forward } => {
                let range = if range.is_empty() {
                    let (target, _) = self.target(unit, forward);
                    range.start.min(target)..range.end.max(target)
                } else {
                    range
                };
                if !range.is_empty() {
                    self.replace(range, "", window, cx);
                }
            }
            Edit::Clipboard(action @ (ClipboardAction::Copy | ClipboardAction::Cut)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(doc.text[range.clone()].to_owned()));
                if action == ClipboardAction::Cut {
                    self.replace(range, "", window, cx);
                }
            }
            Edit::Clipboard(ClipboardAction::Paste) => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.replace(range, &text, window, cx);
                }
            }
            Edit::Clipboard(ClipboardAction::SelectAll) => self.select(
                Selection {
                    anchor: 0,
                    head: doc.text.len(),
                },
                window,
                cx,
            ),
            Edit::Undo { redo } => {
                if self.buffer.undo(redo) {
                    self.updated(true, window, cx);
                }
            }
        }
    }
}
