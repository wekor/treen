//! Dropdown and context menus share selection, keyboard handling and dismissal.
//! A command restores the previous focus before it runs so a dialog it opens can retain focus.
//! Submenus are further levels of the same menu, so one focus target serves every open panel.

mod context_menu;
mod dropdown;
mod interaction;
mod item;
mod view;

pub(crate) use context_menu::OpenContextMenu;
pub use context_menu::{ContextMenuExt, context_menus, open_context_menu};
pub(super) use context_menu::{
    MenuOrigin, context_menu_source, open_context_menu_for, open_pointer_menu, register_keyboard_menu,
};
pub use dropdown::{DropdownMenu, DropdownMenuPopover};
pub use item::{PopupMenuEntry, PopupMenuItem, PopupMenuSub};

use gpui::*;
use treen_base::{MenuPanel, MenuRow, MenuState};

actions!(
    menu,
    [
        /// Open the context menu for the focused item with Shift+F10.
        ShowContextMenu
    ]
);

/// A page can supply a context menu for the keyboard as well as the pointer.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("shift-f10", ShowContextMenu, None)]);
}

type MenuBuilder = dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu;

enum Row {
    Entry(PopupMenuEntry),
    Separator,
}

struct Panel {
    entries: Vec<Row>,
    min_w: Option<Pixels>,
    max_h: Option<Pixels>,
}

impl Panel {
    fn submenu(&self, index: usize) -> Option<&PopupMenuSub> {
        match self.entries.get(index)? {
            Row::Entry(PopupMenuEntry::Sub(submenu)) => Some(submenu),
            _ => None,
        }
    }

    fn take_command(&mut self, index: usize) -> Option<item::Command> {
        match self.entries.get_mut(index)? {
            Row::Entry(PopupMenuEntry::Item(item)) => item.command.take(),
            _ => None,
        }
    }
}

impl PopupMenuEntry {
    fn menu_row(&self) -> MenuRow<'_> {
        MenuRow {
            label: self.content().accessible_name(),
            submenu: matches!(self, Self::Sub(_)),
        }
    }
}

impl MenuPanel for Panel {
    fn row_count(&self) -> usize {
        self.entries.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow<'_>> {
        let Row::Entry(entry) = self.entries.get(index)? else {
            return None;
        };
        (!entry.content().disabled).then(|| entry.menu_row())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Presentation {
    Inline,
    Dropdown,
    Context,
}

/// Shared content and presentation for dropdown and context menus.
///
/// Each builder populates one panel. Submenus join the root's navigation stack
/// when opened and share its focus target.
pub struct PopupMenu {
    state: MenuState<Panel>,
    presentation: Presentation,
}

impl EventEmitter<DismissEvent> for PopupMenu {}

impl Focusable for PopupMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.state.focus().clone()
    }
}

impl PopupMenu {
    fn build_panel(
        focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(Self, &mut Window, &mut Context<Self>) -> Self,
    ) -> Self {
        let panel = Panel {
            entries: Vec::new(),
            min_w: None,
            max_h: None,
        };
        let root = Self {
            state: MenuState::new(panel, focus),
            presentation: Presentation::Inline,
        };
        let mut menu = build(root, window, cx);
        let entries = &mut menu.panel_mut().entries;
        if matches!(entries.last(), Some(Row::Separator)) {
            entries.pop();
        }
        menu
    }

    /// Build a popup menu and populate its entries.
    pub fn build(
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(Self, &mut Window, &mut Context<Self>) -> Self,
    ) -> Entity<Self> {
        cx.new(|cx| Self::build_panel(cx.focus_handle(), window, cx, f))
    }

    fn panel_mut(&mut self) -> &mut Panel {
        self.state.root_mut()
    }

    fn state(&self) -> &MenuState<Panel> {
        &self.state
    }

    fn state_mut(&mut self) -> &mut MenuState<Panel> {
        &mut self.state
    }

    /// Append a [`PopupMenuItem`] or a [`PopupMenuSub`].
    ///
    /// ```
    /// use treen_ui::{Button, menu::{DropdownMenu as _, PopupMenuItem, PopupMenuSub}};
    ///
    /// let menu = Button::new("more").dropdown_menu(|menu, _, _| {
    ///     menu.item(PopupMenuItem::new("Edit"))
    ///         .item(PopupMenuSub::new("Share", |menu, _, _| {
    ///             menu.item(PopupMenuItem::new("Copy link"))
    ///         }))
    /// });
    /// ```
    pub fn item(mut self, item: impl Into<PopupMenuEntry>) -> Self {
        self.panel_mut().entries.push(Row::Entry(item.into()));
        self
    }

    /// Separate adjacent groups without leading, trailing or repeated dividers.
    pub fn separator(mut self) -> Self {
        let entries = &mut self.panel_mut().entries;
        if matches!(entries.last(), Some(Row::Entry(_))) {
            entries.push(Row::Separator);
        }
        self
    }

    fn minimum_width(&self, depth: usize, window: &Window) -> Pixels {
        self.state.levels()[depth].panel.min_w.unwrap_or_else(|| {
            if self.presentation == Presentation::Context {
                rems(9.).to_pixels(window.rem_size())
            } else if depth == 0 {
                rems(8.).to_pixels(window.rem_size())
            } else {
                px(96.)
            }
        })
    }

    /// Set the minimum width of this panel. The root dropdown also follows its trigger.
    pub fn min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.panel_mut().min_w = Some(width.into());
        self
    }

    /// Limit the scrollable area further than the available window height.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.panel_mut().max_h = Some(height.into());
        self
    }

    fn is_empty(&self) -> bool {
        self.state().levels()[0].panel.entries.is_empty()
    }
}

#[cfg(test)]
mod tests;
