//! Menu key bindings, typeahead and keyboard navigation.

use gpui::{Action, App, KeyBinding, KeyDownEvent, Window};

use super::{CONTEXT, MenuEffect, MenuPanel, MenuState, Pointer, PopupAction};
use crate::{LayoutDirection, Step, overlay::bind_popup_keys};

/// A horizontal arrow key in a menu, in physical order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub enum MenuArrow {
    /// The Left key.
    Left,
    /// The Right key.
    Right,
}

impl MenuArrow {
    /// Whether this key opens a submenu. The other key returns to the parent menu.
    pub fn opens(self, direction: LayoutDirection) -> bool {
        (self == Self::Right) != direction.is_rtl()
    }
}

/// Open a menu at the first or last enabled item on a fresh vertical arrow press.
pub fn menu_open_step(event: &KeyDownEvent, window: &Window) -> Option<Step> {
    if event.is_held {
        return None;
    }
    match crate::interaction::ArrowKeys::Vertical.step(event, window)? {
        Step::Next => Some(Step::First),
        Step::Previous => Some(Step::Last),
        Step::First | Step::Last => None,
    }
}

pub(crate) fn bind_keys(cx: &mut App) {
    bind_popup_keys(cx, CONTEXT, CONTEXT);
    cx.bind_keys([
        KeyBinding::new("left", MenuArrow::Left, Some(CONTEXT)),
        KeyBinding::new("right", MenuArrow::Right, Some(CONTEXT)),
    ]);
}

impl<P: MenuPanel> MenuState<P> {
    /// Navigate the active panel, skipping disabled items and separators.
    pub fn step(&mut self, step: Step) -> MenuEffect {
        if self.dismissed {
            return MenuEffect::None;
        }
        let level = &mut self.levels[self.active];
        level.typeahead.clear();
        let panel = &level.panel;
        match step.cycle(panel.row_count(), level.selected, |i| panel.row(i).is_some()) {
            Some(index) => self.highlight(index),
            None => MenuEffect::None,
        }
    }

    /// Apply typeahead only to the keyboard-active panel.
    pub fn type_to_select(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> MenuEffect {
        if self.dismissed || !self.focus.is_focused(window) {
            return MenuEffect::None;
        }
        let level = &mut self.levels[self.active];
        let panel = &level.panel;
        let label = |i| panel.row(i)?.label.cloned();
        match level
            .typeahead
            .find(event, panel.row_count(), level.selected, label, window, cx)
        {
            Some(index) => self.highlight(index),
            None => MenuEffect::None,
        }
    }

    fn highlight(&mut self, index: usize) -> MenuEffect {
        let level = &mut self.levels[self.active];
        level.selected = Some(index);
        level.scroll.scroll_to_item(index);
        if level.open.is_some_and(|open| open != index) {
            self.close_from(self.active);
        }
        self.pointer = Pointer::default();
        MenuEffect::Redraw
    }

    fn return_to_parent(&mut self, depth: usize) -> MenuEffect {
        let parent = depth - 1;
        let trigger = self.levels[parent].open.expect("a submenu has a trigger");
        self.close_from(parent);
        self.active = parent;
        self.levels[parent].typeahead.clear();
        self.highlight(trigger)
    }

    /// Escape closes the deepest visible panel first, including one opened by hover.
    pub fn command(&mut self, action: PopupAction) -> MenuEffect {
        if self.dismissed {
            return MenuEffect::None;
        }
        match action {
            PopupAction::Move(step) => self.step(step),
            PopupAction::Confirm => self.levels[self.active]
                .selected
                .map_or(MenuEffect::None, |ix| self.activate(self.active, ix, true)),
            PopupAction::Dismiss if self.levels.len() > 1 => self.return_to_parent(self.levels.len() - 1),
            PopupAction::Dismiss => MenuEffect::Dismiss,
            PopupAction::Traverse { backwards } => MenuEffect::Traverse { backwards },
            PopupAction::Open => MenuEffect::None,
        }
    }

    /// The logical end arrow enters a child. The opposite arrow returns to its trigger.
    pub fn arrow(&mut self, arrow: MenuArrow, direction: LayoutDirection) -> MenuEffect {
        if self.dismissed {
            return MenuEffect::None;
        }
        let depth = self.active;
        if arrow.opens(direction) {
            if let Some(index) = self.levels[depth].selected
                && self.levels[depth].panel.row(index).is_some_and(|row| row.submenu)
            {
                return MenuEffect::Open {
                    depth,
                    index,
                    enter: true,
                };
            }
        } else if depth > 0 {
            return self.return_to_parent(depth);
        }
        MenuEffect::None
    }
}
