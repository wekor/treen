//! Commands and submenu triggers share their appearance, but have distinct activation paths.

use gpui::{Action, AnyElement, App, ClickEvent, Context, IntoElement, SharedString, Window};

use super::{MenuBuilder, PopupMenu};
use crate::Icon;

type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OnClick = Box<dyn FnOnce(&ClickEvent, &mut Window, &mut App)>;

pub(super) enum Command {
    Click(OnClick),
    Action(Box<dyn Action>),
}

pub(super) enum Label {
    Text(SharedString),
    Element(Draw),
}

pub(super) struct Content {
    pub(super) label: Label,
    pub(super) icon: Option<Icon>,
    pub(super) disabled: bool,
    name: Option<SharedString>,
}

impl Content {
    fn new(label: Label) -> Self {
        Self {
            label,
            icon: None,
            disabled: false,
            name: None,
        }
    }

    fn text(label: impl Into<SharedString>) -> Self {
        Self::new(Label::Text(label.into()))
    }

    fn element<E: IntoElement>(draw: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self::new(Label::Element(Box::new(move |w, cx| draw(w, cx).into_any_element())))
    }

    pub(super) fn accessible_name(&self) -> Option<&SharedString> {
        self.name.as_ref().or(match &self.label {
            Label::Text(text) => Some(text),
            Label::Element(_) => None,
        })
    }
}

/// A menu command. Use [`PopupMenuSub`] to open another panel.
#[must_use]
pub struct PopupMenuItem {
    pub(super) content: Content,
    pub(super) destructive: bool,
    pub(super) command: Option<Command>,
}

impl PopupMenuItem {
    /// Create a menu item with a text label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with_content(Content::text(label))
    }

    /// Render custom content in place of a text label.
    pub fn element<E: IntoElement>(draw: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self::with_content(Content::element(draw))
    }

    fn with_content(content: Content) -> Self {
        Self {
            content,
            destructive: false,
            command: None,
        }
    }

    /// Set the name used by assistive technology and typeahead.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.content.name = Some(label.into());
        self
    }

    /// Display an icon before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// Prevent activation without removing the item.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.content.disabled = disabled;
        self
    }

    /// Use the theme's destructive action colors.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Run once after dismissal. The handler can consume captured values.
    /// Replaces any previous handler or action.
    pub fn on_click(mut self, f: impl FnOnce(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.command = Some(Command::Click(Box::new(f)));
        self
    }

    /// Show the binding for the original focus and dispatch after restoring it.
    /// Replaces any previous handler or action.
    pub fn action(mut self, action: impl Action) -> Self {
        self.command = Some(Command::Action(Box::new(action)));
        self
    }
}

/// A trigger that builds a child panel each time it opens. Empty panels stay closed.
///
/// A submenu has no command or click handler of its own.
///
/// ```compile_fail,E0599
/// use treen_ui::menu::PopupMenuSub;
/// PopupMenuSub::new("Share", |menu, _, _| menu).on_click(|_, _, _| {});
/// ```
///
/// ```compile_fail,E0599
/// use treen_ui::menu::PopupMenuSub;
/// PopupMenuSub::new("Share", |menu, _, _| menu).action(gpui::NoAction);
/// ```
#[must_use]
pub struct PopupMenuSub {
    pub(super) content: Content,
    pub(super) build: Box<MenuBuilder>,
}

impl PopupMenuSub {
    /// Create a submenu with a text label.
    pub fn new(
        label: impl Into<SharedString>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            content: Content::text(label),
            build: Box::new(build),
        }
    }

    /// Render custom trigger content. Use [`Self::accessibility_label`] to name the trigger and panel.
    pub fn element<E: IntoElement>(
        draw: impl Fn(&mut Window, &mut App) -> E + 'static,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            content: Content::element(draw),
            build: Box::new(build),
        }
    }

    /// Set the name used by the trigger, its child panel and typeahead.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.content.name = Some(label.into());
        self
    }

    /// Display an icon before the trigger label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// Prevent selection and opening without removing the trigger.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.content.disabled = disabled;
        self
    }
}

/// Either kind of entry accepted by [`PopupMenu::item`].
pub enum PopupMenuEntry {
    /// A command that dismisses the menu.
    Item(PopupMenuItem),
    /// A trigger that opens another panel.
    Sub(PopupMenuSub),
}

impl From<PopupMenuItem> for PopupMenuEntry {
    fn from(item: PopupMenuItem) -> Self {
        Self::Item(item)
    }
}

impl From<PopupMenuSub> for PopupMenuEntry {
    fn from(submenu: PopupMenuSub) -> Self {
        Self::Sub(submenu)
    }
}

impl PopupMenuEntry {
    pub(super) fn content(&self) -> &Content {
        match self {
            Self::Item(item) => &item.content,
            Self::Sub(submenu) => &submenu.content,
        }
    }
}
