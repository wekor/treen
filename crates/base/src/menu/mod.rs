//! Open panels share one focus target. Each panel keeps its own selection and scroll position.

mod keys;
mod pointer;
#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::*;

use crate::{PopupAction, Step, Typeahead, overlay::FocusReturn};
pub(super) use keys::bind_keys;
pub use keys::{MenuArrow, menu_open_step};
use pointer::Pointer;

const CONTEXT: &str = "TreenMenu";

/// The name and submenu state shared by navigation and accessibility.
pub struct MenuRow<'a> {
    /// The accessible name used for prefix matching, if available.
    pub label: Option<&'a SharedString>,
    /// Whether activation opens a child panel.
    pub submenu: bool,
}

/// The contents of one menu panel. Indices include separators and disabled items.
pub trait MenuPanel {
    /// Total number of laid-out rows.
    fn row_count(&self) -> usize;

    /// Return `None` for separators, disabled rows and out-of-range indices.
    fn row(&self, index: usize) -> Option<MenuRow<'_>>;
}

/// A panel and its navigation state. Only the active panel receives keyboard input.
pub struct MenuLevel<P> {
    /// The caller's entries and panel-specific configuration.
    pub panel: P,
    /// Highlighted row, including pointer selection.
    pub selected: Option<usize>,
    /// Row that anchors the next panel, even while crossing a sibling.
    pub open: Option<usize>,
    /// Scroll position and measured row bounds shared with the view.
    pub scroll: ScrollHandle,
    pressed: Option<usize>,
    typeahead: Typeahead,
}

impl<P> MenuLevel<P> {
    fn new(panel: P, scroll: ScrollHandle) -> Self {
        Self {
            panel,
            selected: None,
            open: None,
            scroll,
            pressed: None,
            typeahead: Typeahead::default(),
        }
    }
}

/// Work the owner must perform after a menu interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum MenuEffect {
    /// No change.
    None,
    /// Selection or the path of open panels changed.
    Redraw,
    /// Schedule a pointer check after the given dwell or travel time.
    Wait(Duration),
    /// Supply the child panel through [`MenuState::open_submenu`] or [`MenuState::open_submenu_from`].
    Open {
        /// Parent panel.
        depth: usize,
        /// Trigger row.
        index: usize,
        /// Move keyboard selection into the child.
        enter: bool,
    },
    /// Dismiss the whole menu before running this command.
    Invoke {
        /// Panel containing the command.
        depth: usize,
        /// Command row.
        index: usize,
    },
    /// Dismiss the whole menu without a command.
    Dismiss,
    /// Dismiss and continue tab traversal from the trigger.
    Traverse {
        /// Whether Shift was held.
        backwards: bool,
    },
}

/// Interaction state shared by dropdown and context menus. Panels live in a
/// single stack so closing a branch also drops its rows and scroll handles.
pub struct MenuState<P> {
    levels: Vec<MenuLevel<P>>,
    active: usize,
    focus: FocusHandle,
    restore: Option<FocusReturn>,
    dismissed: bool,
    pointer: Pointer,
}

impl<P: MenuPanel> MenuState<P> {
    /// Start with a single root panel and no selection.
    pub fn new(root: P, focus: FocusHandle) -> Self {
        Self {
            levels: vec![MenuLevel::new(root, ScrollHandle::new())],
            active: 0,
            focus,
            restore: None,
            dismissed: false,
            pointer: Pointer::default(),
        }
    }

    /// Panels in rendering order, starting with the root.
    pub fn levels(&self) -> &[MenuLevel<P>] {
        &self.levels
    }

    /// The root panel, for populating a menu before it is shown.
    pub fn root_mut(&mut self) -> &mut P {
        &mut self.levels[0].panel
    }

    /// Access a panel for command dispatch. Keep the row order stable while it is visible.
    pub fn panel_mut(&mut self, depth: usize) -> Option<&mut P> {
        self.levels.get_mut(depth).map(|level| &mut level.panel)
    }

    /// Depth of the panel receiving keyboard input.
    pub fn active_depth(&self) -> usize {
        self.active
    }

    /// All panels share this focus target.
    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// Original focus for command dispatch and shortcut resolution.
    pub fn target(&self) -> Option<FocusHandle> {
        self.restore.as_ref().and_then(FocusReturn::target)
    }

    /// Capture the return target before focusing the menu.
    pub fn focus_from(&mut self, trigger: Option<&FocusHandle>, window: &mut Window, cx: &mut App) {
        self.restore = trigger.map(|handle| FocusReturn::capture(handle, window));
        self.focus.focus(window, cx);
    }

    /// Whether this menu has already closed.
    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    /// Restore focus once, unless another control already took it.
    /// Only the first call should emit a dismissal or run a command.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut App) -> bool {
        if self.dismissed {
            return false;
        }
        self.dismissed = true;
        self.pointer = Pointer::default();
        let restore = self.restore.take();
        if self.focus.is_focused(window) {
            if let Some(target) = restore.and_then(|target| target.resolve(window)) {
                target.focus(window, cx);
            } else {
                window.blur(cx);
            }
        }
        true
    }

    fn close_from(&mut self, depth: usize) {
        self.levels.truncate(depth + 1);
        self.levels[depth].open = None;
        self.active = self.active.min(depth);
    }

    /// Close a branch whose trigger scrolled out of view.
    pub fn anchor_hidden(&mut self, depth: usize) {
        if self.levels.get(depth).is_some_and(|level| level.open.is_some()) {
            self.pointer = Pointer::default();
            self.close_from(depth);
            self.levels[depth].selected = None;
        }
    }

    /// Build only the requested child panel. Entering an open panel reuses its rows.
    /// An empty child closes the previous branch.
    pub fn open_submenu(&mut self, depth: usize, index: usize, enter: bool, build: impl FnOnce(&P) -> P) {
        self.open_level(depth, index, enter, |parent, _| (build(parent), None));
    }

    /// Use the same builder for root menus and submenus. Only the root panel and
    /// its scroll handle move into this menu. Navigation stays with the parent.
    pub fn open_submenu_from(
        &mut self,
        depth: usize,
        index: usize,
        enter: bool,
        build: impl FnOnce(&P, FocusHandle) -> Self,
    ) {
        self.open_level(depth, index, enter, |parent, focus| {
            let root = build(parent, focus.clone()).levels.swap_remove(0);
            (root.panel, Some(root.scroll))
        });
    }

    fn open_level(
        &mut self,
        depth: usize,
        index: usize,
        enter: bool,
        build: impl FnOnce(&P, &FocusHandle) -> (P, Option<ScrollHandle>),
    ) {
        let Some(parent) = self.levels.get(depth) else { return };
        if self.dismissed || !parent.panel.row(index).is_some_and(|row| row.submenu) {
            return;
        }
        if enter {
            self.pointer = Pointer::default();
        }
        if parent.open != Some(index) {
            let (child, scroll) = build(&parent.panel, &self.focus);
            self.close_from(depth);
            if child.row_count() == 0 {
                return;
            }
            self.levels[depth].open = Some(index);
            self.levels.push(MenuLevel::new(child, scroll.unwrap_or_default()));
        }
        self.levels[depth].selected = Some(index);
        self.close_from(depth + 1);
        self.active = depth;
        if enter {
            self.active += 1;
            self.levels[self.active].selected = None;
            let _ = self.step(Step::First);
        }
    }

    /// Attach menu item semantics to a visible row, including disabled entries.
    /// The owner dispatches the activation against the current panel.
    pub fn bind_row(
        &self,
        row: Div,
        depth: usize,
        index: usize,
        item: MenuRow<'_>,
        activate: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let level = self.levels.get(depth);
        let mut row = row.id(("menu-item", index)).role(Role::MenuItem);
        if let Some(label) = item.label {
            row = row.aria_label(label.clone());
        }
        if item.submenu {
            row = row.aria_expanded(level.is_some_and(|level| level.open == Some(index)));
        }
        let Some(level) = level.filter(|level| level.panel.row(index).is_some()) else {
            return row.a11y_synthetic_children(|t| t.parent_node().set_disabled());
        };
        if self.active == depth && level.selected == Some(index) {
            row = row.aria_active_descendant();
        }
        row.on_a11y_action(AccessibleAction::Click, move |_, w, cx| activate(w, cx))
    }

    /// Resolve activation from the keyboard, pointer or assistive technology.
    pub fn activate(&self, depth: usize, index: usize, enter: bool) -> MenuEffect {
        if self.dismissed {
            return MenuEffect::None;
        }
        match self.levels.get(depth).and_then(|level| level.panel.row(index)) {
            Some(row) if row.submenu => MenuEffect::Open { depth, index, enter },
            Some(_) => MenuEffect::Invoke { depth, index },
            None => MenuEffect::None,
        }
    }
}

/// A single focus target for a menu that reports its active descendant.
pub fn menu(
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    handle: impl Fn(&PopupAction, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Menu)
        .key_context(CONTEXT)
        .track_focus(focus)
        .on_action(handle)
        .occlude()
}
