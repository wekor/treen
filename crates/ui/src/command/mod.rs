//! A search field over a filtered list of commands, inline or as a dialog.
//! Treen Base owns the query, filtering, highlight and keyboard navigation.

mod view;

use std::rc::Rc;

use gpui::*;
use treen_base::command::CommandEntry;

use crate::{Icon, Overlay, OverlayId};

/// Commands, query and highlight for one [`Command`]. Create it once and keep it in the view.
pub type CommandState = treen_base::command::CommandState<CommandItem>;

/// Consecutive commands under an optional heading.
pub type CommandGroup = treen_base::command::CommandGroup<CommandItem>;

type OnSelect = Rc<dyn Fn(&mut Window, &mut App)>;

/// One command with an optional icon, shortcut hint and handler.
#[derive(Clone)]
#[must_use]
pub struct CommandItem {
    label: SharedString,
    keywords: Vec<SharedString>,
    icon: Option<Icon>,
    shortcut: Option<Keystroke>,
    disabled: bool,
    on_select: Option<OnSelect>,
}

impl CommandItem {
    /// Create a command. The label is displayed, searched and read by screen readers.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            keywords: Vec::new(),
            icon: None,
            shortcut: None,
            disabled: false,
            on_select: None,
        }
    }

    /// Match these hidden terms as well as the label.
    pub fn keywords<S: Into<SharedString>>(mut self, keywords: impl IntoIterator<Item = S>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// Display an icon before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Show a shortcut at the end of the row. The host registers the key binding itself.
    pub fn shortcut(mut self, shortcut: Keystroke) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Keep the command visible but prevent highlighting and running it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Run when the user presses Enter on the command or clicks it.
    pub fn on_select(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl CommandEntry for CommandItem {
    fn label(&self) -> SharedString {
        self.label.clone()
    }

    fn keywords(&self) -> &[SharedString] {
        &self.keywords
    }

    fn disabled(&self) -> bool {
        self.disabled
    }
}

/// A search field and command list backed by a persistent [`CommandState`].
///
/// Typing filters by label and keywords. Up and Down move the highlight and Enter runs it.
/// The list has the popover background and no border. Add one with `.border_1()` when it
/// sits directly on a page.
///
/// ```no_run
/// use gpui::{AppContext, Context, Entity, IntoElement, Window};
/// # use treen_ui as treen;
/// use treen::{Command, CommandGroup, CommandItem, CommandState, IconName};
///
/// struct Page { command: Entity<CommandState> }
///
/// impl Page {
///     fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
///         let groups = vec![
///             CommandGroup::new("Suggestions")
///                 .item(CommandItem::new("Calendar").icon(IconName::Calendar).on_select(|_, _| {}))
///                 .item(CommandItem::new("Calculator").keywords(["math"]).disabled(true)),
///         ];
///         Self { command: cx.new(|cx| CommandState::new(groups, window, cx)) }
///     }
///
///     fn palette(&self) -> impl IntoElement {
///         Command::new(&self.command).placeholder("Type a command or search…")
///     }
/// }
/// ```
#[derive(Clone, IntoElement)]
#[must_use]
pub struct Command {
    state: Entity<CommandState>,
    placeholder: Option<SharedString>,
    empty: Option<SharedString>,
    max_height: Option<Pixels>,
    label: Option<SharedString>,
    before_select: Option<OnSelect>,
    dialog: Option<OverlayId>,
    style: StyleRefinement,
}

impl Command {
    /// Render an existing list. Reuse the same state across renders to keep the query and highlight.
    pub fn new(state: &Entity<CommandState>) -> Self {
        Self {
            state: state.clone(),
            placeholder: None,
            empty: None,
            max_height: None,
            label: None,
            before_select: None,
            dialog: None,
            style: StyleRefinement::default(),
        }
    }

    /// Hint shown in the empty search field.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// Text shown when no command matches the query.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// Limit the scrollable rows to this height (18 rem by default).
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.max_height = Some(height.into());
        self
    }

    /// Name the search field for screen readers. Defaults to the placeholder.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Run before the handler of any command, for example to close the surrounding popover.
    pub fn on_select(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.before_select = Some(Rc::new(f));
        self
    }

    /// Open this command list as a dialog. Widths such as `.w(px(520.))` apply to the dialog.
    /// Opening the same state again returns the existing dialog and preserves its query.
    pub fn open(mut self, window: &mut Window, cx: &mut App) -> OverlayId {
        crate::overlay::open(window, cx, Some(self.state.entity_id()), |id, window, cx| {
            self.state.update(cx, |s, cx| s.reset(window, cx));
            self.dialog = Some(id);
            Overlay::dialog(move |d, window, cx| view::dialog(d, self.clone(), window, cx))
        })
    }
}

impl Styled for Command {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Open the commands as a dialog with an empty query. Repeated calls for the same state in
/// this window return the open dialog without clearing the query or moving the highlight.
/// Running a command closes the dialog and restores focus before calling its handler.
/// Escape and a click outside close it without running anything.
///
/// Bind this to a shortcut such as Cmd-K in the host application. Use [`Command::open`]
/// to customize the width or other options.
pub fn open_command(state: &Entity<CommandState>, window: &mut Window, cx: &mut App) -> OverlayId {
    Command::new(state).open(window, cx)
}

#[cfg(test)]
mod tests;
