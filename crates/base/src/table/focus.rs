//! Preserve embedded controls while their columns scroll out of the viewport.

use gpui::{App, Div, Element, FocusHandle, Stateful, Window};
use std::ops::Range;

/// Passive focus scopes for virtualized columns. No additional Tab stops are created.
#[derive(Default)]
pub struct CellFocus {
    scope: Option<FocusHandle>,
    last_untracked: Option<Range<usize>>,
}

impl CellFocus {
    /// Call during table prepaint. Return the former visible range to keep for one frame
    /// when a cell gained focus and scrolled out before row scopes were installed.
    pub fn prepare(
        &mut self,
        overflow: bool,
        visible: &Range<usize>,
        scrollable: &Range<usize>,
        window: &mut Window,
        cx: &App,
    ) -> Option<Range<usize>> {
        if !overflow {
            *self = Self::default();
            return None;
        }
        let scope = self.scope.get_or_insert_with(|| cx.focus_handle());
        window.set_focus_handle(scope, cx);
        if visible == scrollable || !scope.contains_focused(window, cx) {
            self.last_untracked = Some(visible.clone());
            None
        } else {
            self.last_untracked.take()
        }
    }

    /// Attach this scope to the scrolling cells during prepaint. A focused row keeps
    /// its controls mounted even if a key press and its release span a horizontal scroll.
    pub fn row_scope(&self, row: &Stateful<Div>, window: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        if self.scope.is_none() || self.last_untracked.is_some() {
            return None;
        }
        let id = Element::id(row)?;
        Some(crate::interaction::stored_focus(&id, window, cx))
    }
}
