//! Persistent query, filtering and highlight for a searchable list of commands.
//! The view supplies the search field frame, row content and what running a command does.

mod rows;
#[cfg(test)]
mod tests;

use crate::input::{InputEvent, InputState};
use crate::{ListRevision, Step, VirtualList};
use gpui::*;
pub use rows::{CommandRow, OnRun, list, list_with_index, root};

/// How a command list reads one entry.
///
/// Cloning should be cheap. The list hands a clone to the view when the user runs a command.
pub trait CommandEntry: Clone + 'static {
    /// Text used for search and screen readers.
    fn label(&self) -> SharedString;

    /// Extra search terms that are not displayed.
    fn keywords(&self) -> &[SharedString] {
        &[]
    }

    /// A disabled entry stays visible but cannot be highlighted or run.
    fn disabled(&self) -> bool {
        false
    }
}

// Whitespace separates fields so a single search term cannot span two of them.
fn search_text(item: &impl CommandEntry) -> Box<str> {
    let label = item.label();
    let keywords = item.keywords();
    if keywords.is_empty() {
        return label.to_lowercase().into_boxed_str();
    }
    let extra = keywords.iter().map(|word| word.len() + 1).sum::<usize>();
    let mut text = String::with_capacity(label.len() + extra);
    text.push_str(&label);
    for word in keywords {
        text.push('\n');
        text.push_str(word);
    }
    if text.is_ascii() {
        text.make_ascii_lowercase();
    } else {
        text = text.to_lowercase();
    }
    text.into_boxed_str()
}

/// Consecutive commands under an optional heading. A group without matches is hidden.
#[must_use]
pub struct CommandGroup<T> {
    heading: Option<SharedString>,
    items: Vec<T>,
}

impl<T> CommandGroup<T> {
    /// Start an empty group with a heading.
    pub fn new(heading: impl Into<SharedString>) -> Self {
        Self {
            heading: Some(heading.into()),
            items: Vec::new(),
        }
    }

    /// Start an empty group without a heading.
    pub fn untitled() -> Self {
        Self {
            heading: None,
            items: Vec::new(),
        }
    }

    /// Append one command.
    pub fn item(mut self, item: T) -> Self {
        self.items.push(item);
        self
    }

    /// Append several commands in order.
    pub fn items(mut self, items: impl IntoIterator<Item = T>) -> Self {
        self.items.extend(items);
        self
    }
}

/// One visible line of the filtered list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandLine {
    /// The heading of the group at this index.
    Heading(usize),
    /// The command at this index, counted across all groups.
    Item(usize),
}

/// Commands, the search editor and the highlight for one command list.
///
/// Create once and keep it in the view. Typing filters by label and keywords, ignoring case.
/// Every word of the query must appear. Matches keep their original order.
pub struct CommandState<T: CommandEntry> {
    headings: Vec<Option<SharedString>>,
    items: Vec<T>,
    /// The group of each item. Items of one group are adjacent.
    groups: Vec<usize>,
    // Built on the first nonempty query, discarded when the owner replaces the commands.
    search_text: Option<Vec<Box<str>>>,
    lines: Vec<CommandLine>,
    /// Positions in the filtered list, including group headings.
    first_enabled: Option<usize>,
    highlighted_line: Option<usize>,
    input: Entity<InputState>,
    _input: Subscription,
    list: VirtualList,
    /// Reject events from rows drawn before a query or data change.
    revision: ListRevision,
}

impl<T: CommandEntry> CommandState<T> {
    /// Create the search editor and highlight the first enabled command.
    pub fn new(groups: Vec<CommandGroup<T>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).in_combo_box());
        let _input = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter(cx);
            }
        });
        let mut state = Self {
            headings: Vec::new(),
            items: Vec::new(),
            groups: Vec::new(),
            search_text: None,
            lines: Vec::new(),
            first_enabled: None,
            highlighted_line: None,
            input,
            _input,
            list: VirtualList::measured(window.line_height()),
            revision: ListRevision::default(),
        };
        state.install(groups);
        state.rebuild(cx);
        state
    }

    fn install(&mut self, groups: Vec<CommandGroup<T>>) {
        self.headings.clear();
        self.items.clear();
        self.groups.clear();
        self.search_text = None;
        for (index, group) in groups.into_iter().enumerate() {
            self.headings.push(group.heading);
            self.groups.resize(self.groups.len() + group.items.len(), index);
            self.items.extend(group.items);
        }
    }

    /// Replace the commands, keeping the query. The highlight returns to the first match.
    pub fn set_groups(&mut self, groups: Vec<CommandGroup<T>>, cx: &mut Context<Self>) {
        self.install(groups);
        self.filter(cx);
    }

    /// The search editor. Draw it inside [`root`], which hosts its focus and keyboard bindings.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Clear the query and return to the first command, as when a palette reopens.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.filter(cx);
    }

    /// Headings and commands in the order shown by the current query.
    pub fn lines(&self) -> &[CommandLine] {
        &self.lines
    }

    /// Whether this line starts a visible group, even when it has no heading.
    pub fn starts_group(&self, line: usize) -> bool {
        let group = |i| match *self.lines.get(i)? {
            CommandLine::Heading(group) => Some(group),
            CommandLine::Item(item) => Some(self.groups[item]),
        };
        group(line).is_some_and(|current| line == 0 || group(line - 1) != Some(current))
    }

    /// Use the view's item height to estimate the unmeasured part of the list.
    pub fn set_estimated_row_height(&self, height: Pixels) {
        self.list.set_estimated_height(height);
    }

    /// The heading of a group, if it has one.
    pub fn heading(&self, group: usize) -> Option<&SharedString> {
        self.headings.get(group)?.as_ref()
    }

    /// A command by its index across all groups.
    pub fn item(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    /// Index of the command under the pointer or keyboard cursor.
    pub fn highlighted(&self) -> Option<usize> {
        self.item_index(self.highlighted_line?)
    }

    /// Scroll position of the virtualized lines.
    pub fn scroll(&self) -> crate::ScrollTarget {
        self.list.scroll()
    }

    fn rebuild(&mut self, cx: &App) {
        let query = self.input.read(cx).value().to_lowercase();
        let terms: Vec<&str> = query.split_whitespace().collect();
        self.revision.advance();
        self.lines.clear();
        let labels = (!terms.is_empty()).then(|| {
            self.search_text
                .get_or_insert_with(|| self.items.iter().map(search_text).collect())
        });
        let mut shown_group = None;
        for (index, &group) in self.groups.iter().enumerate() {
            if let Some(labels) = &labels
                && !terms.iter().all(|term| labels[index].contains(term))
            {
                continue;
            }
            if shown_group != Some(group) {
                shown_group = Some(group);
                if self.headings[group].is_some() {
                    self.lines.push(CommandLine::Heading(group));
                }
            }
            self.lines.push(CommandLine::Item(index));
        }
        self.first_enabled = (0..self.lines.len()).find(|&line| self.enabled_line(line));
        self.highlighted_line = self.first_enabled;
        self.reveal_highlight();
    }

    fn filter(&mut self, cx: &mut Context<Self>) {
        self.rebuild(cx);
        cx.notify();
    }

    fn item_index(&self, line: usize) -> Option<usize> {
        match self.lines.get(line)? {
            CommandLine::Item(index) => Some(*index),
            CommandLine::Heading(_) => None,
        }
    }

    fn enabled_line(&self, line: usize) -> bool {
        self.item_index(line).is_some_and(|index| !self.items[index].disabled())
    }

    fn reveal_highlight(&self) {
        match self.highlighted_line {
            // Bottom alignment clamps to the top when the heading and leading disabled rows fit.
            Some(line) if Some(line) == self.first_enabled => self.list.scroll_to_item(line, ScrollStrategy::Bottom),
            Some(line) => self.list.reveal(line),
            None => self.list.scroll_to_top(),
        }
    }

    /// Move through the visible commands, skipping disabled ones and wrapping at either end.
    pub fn move_highlight(&mut self, step: Step, cx: &mut Context<Self>) {
        let Some(line) = step.cycle(self.lines.len(), self.highlighted_line, |line| self.enabled_line(line)) else {
            return;
        };
        self.highlighted_line = Some(line);
        self.reveal_highlight();
        cx.notify();
    }

    /// The highlighted command, for the view to run.
    pub fn confirm(&self) -> Option<T> {
        self.pick(self.highlighted_line?, self.revision)
    }

    fn pick(&self, line: usize, revision: ListRevision) -> Option<T> {
        if self.revision != revision {
            return None;
        }
        let item = &self.items[self.item_index(line)?];
        (!item.disabled()).then(|| item.clone())
    }
}
