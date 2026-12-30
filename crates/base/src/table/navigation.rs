//! A single table focus target with an active data row, independent of the viewport.

use crate::{ListRevision, Step, interaction::ChildPress};
use gpui::*;
use std::rc::Rc;

const CONTEXT: &str = "TreenTableRows";

/// Navigation within the data rows, excluding the header and totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub enum RowCommand {
    /// Move the active row without activating it.
    Move(Step),
    /// Invoke the active row's command.
    Activate,
}

pub(crate) fn bind_keys(cx: &mut App) {
    use RowCommand::{Activate, Move};
    cx.bind_keys([
        KeyBinding::new("up", Move(Step::Previous), Some(CONTEXT)),
        KeyBinding::new("down", Move(Step::Next), Some(CONTEXT)),
        KeyBinding::new("home", Move(Step::First), Some(CONTEXT)),
        KeyBinding::new("end", Move(Step::Last), Some(CONTEXT)),
        KeyBinding::new("enter", Activate, Some(CONTEXT)),
        KeyBinding::new("space", Activate, Some(CONTEXT)),
    ]);
}

/// Give a table one Tab stop for row actions. Cell controls keep their own keys.
pub fn navigable(
    table: Stateful<Div>,
    focus: &FocusHandle,
    handle: impl Fn(RowCommand, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let focus = focus.clone().tab_stop(true);
    table
        .track_focus(&focus)
        .key_context(CONTEXT)
        .on_action(move |command: &RowCommand, window, cx| {
            if focus.is_focused(window) {
                handle(*command, window, cx);
            } else {
                cx.propagate();
            }
        })
}

/// Input captured by a rendered table. Pass it to [RowNavigation::apply] on the live table.
#[derive(Clone, Copy)]
pub struct RowRequest {
    revision: ListRevision,
    input: RowInput,
}

#[derive(Clone, Copy)]
enum RowInput {
    Keyboard(RowCommand),
    Click(usize),
}

/// Deliver input to the owner of the current rows.
pub type OnRowRequest = Rc<dyn Fn(RowRequest, &mut Window, &mut App)>;

/// Navigation state for interactive tables only. The owner keeps the actual data and viewport.
pub struct RowNavigation {
    focus: FocusHandle,
    active: usize,
    reveal: bool,
    press: ChildPress,
    revision: ListRevision,
    /// The owner may replace the handler without losing the active row.
    pub on_request: OnRowRequest,
}

impl RowNavigation {
    /// Create a single tab stop for all of a table's data rows.
    pub fn new(on_request: OnRowRequest, cx: &App) -> Self {
        Self {
            focus: cx.focus_handle(),
            active: 0,
            reveal: false,
            press: ChildPress::default(),
            revision: ListRevision::default(),
            on_request,
        }
    }

    /// Invalidate old input and follow the active row by key, falling back to the first row.
    pub fn remap<T>(&mut self, before: &[T], after: &[T], key: Option<&dyn Fn(&T) -> ElementId>) {
        self.revision.advance();
        let next = key.and_then(|key| {
            let id = key(before.get(self.active)?);
            // Refreshes that preserve order only need the two active keys.
            if after.get(self.active).is_some_and(|row| key(row) == id) {
                return Some(self.active);
            }
            after.iter().position(|row| key(row) == id)
        });
        let active = next.unwrap_or(0);
        self.reveal |= active != self.active;
        self.active = active;
    }

    /// Consume a pending scroll only when the table owns keyboard focus.
    pub fn take_reveal(&mut self, window: &Window) -> Option<usize> {
        if self.reveal && self.focus.is_focused(window) {
            self.reveal = false;
            Some(self.active)
        } else {
            None
        }
    }

    /// Apply input to the current data and return an index only for a valid activation.
    /// Moving focus requests a reveal on the next render, without invoking a row action.
    pub fn apply<V: 'static>(
        &mut self,
        request: RowRequest,
        count: usize,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Option<usize> {
        if request.revision != self.revision || count == 0 {
            return None;
        }
        let index = match request.input {
            RowInput::Keyboard(RowCommand::Move(step)) => {
                self.active = step.bounded(count, Some(self.active))?;
                self.reveal = true;
                cx.notify();
                return None;
            }
            RowInput::Keyboard(RowCommand::Activate) => self.active,
            RowInput::Click(index) => index,
        };
        if index >= count {
            return None;
        }
        self.active = index;
        self.reveal = false;
        self.focus.focus(window, cx);
        cx.notify();
        Some(index)
    }

    /// Bind keyboard actions to the table, leaving focused cell controls in charge of their keys.
    pub fn bind(&self, table: Stateful<Div>) -> Stateful<Div> {
        let revision = self.revision;
        let dispatch = self.on_request.clone();
        navigable(self.press.bind(table), &self.focus, move |command, window, cx| {
            dispatch(
                RowRequest {
                    revision,
                    input: RowInput::Keyboard(command),
                },
                window,
                cx,
            );
        })
    }

    /// Mark the active descendant and bind row activation. The view draws its own focus ring.
    pub fn bind_row(
        &self,
        mut row: Stateful<Div>,
        index: usize,
        window: &Window,
        ring: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    ) -> Stateful<Div> {
        if self.active == index && self.focus.is_focused(window) {
            row = row.aria_active_descendant();
            if window.last_input_was_keyboard() {
                row = ring(row);
            }
        }
        let request = RowRequest {
            revision: self.revision,
            input: RowInput::Click(index),
        };
        let dispatch = self.on_request.clone();
        self.press
            .on_click(row, move |_, window, cx| dispatch(request, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{RowCommand, RowInput, RowNavigation, RowRequest, Step};
    use gpui::{AppContext, TestAppContext};
    use std::rc::Rc;

    #[test]
    fn refresh_keeps_the_last_row_in_constant_time_and_rejects_previous_input() {
        use std::cell::Cell;
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|window, cx| {
            let nav = cx.new(|cx| RowNavigation::new(Rc::new(|_, _, _| unreachable!()), cx));
            nav.update(cx, |nav, cx| {
                let rows: Vec<usize> = (0..10_000).collect();
                let revision = nav.revision;
                let press = |command| RowRequest {
                    revision,
                    input: RowInput::Keyboard(command),
                };
                let last = press(RowCommand::Move(Step::Last));
                nav.focus.focus(window, cx);
                assert_eq!(nav.apply(last, rows.len(), window, cx), None);
                assert_eq!(nav.take_reveal(window), Some(9999));
                let calls = Cell::new(0);
                let key = |&id: &usize| {
                    calls.set(calls.get() + 1);
                    id.into()
                };
                nav.remap(&rows, &rows, Some(&key));
                assert_eq!(calls.get(), 2);
                assert_eq!(nav.active, 9999);
                assert_eq!(nav.take_reveal(window), None);
                for command in [RowCommand::Activate, RowCommand::Move(Step::First)] {
                    assert_eq!(nav.apply(press(command), rows.len(), window, cx), None);
                }
                assert_eq!(nav.active, 9999);
                let other = cx.focus_handle();
                other.focus(window, cx);
                nav.remap(&rows, &rows[..1], Some(&key));
                assert_eq!(nav.take_reveal(window), None);
                assert!(other.is_focused(window));
                nav.focus.focus(window, cx);
                assert_eq!(nav.take_reveal(window), Some(0));
                assert_eq!(nav.take_reveal(window), None);
            });
        });
    }
}
