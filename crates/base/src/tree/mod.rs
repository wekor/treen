//! Single-selection tree interaction. The view supplies the row content and scrollbar.

mod model;
#[cfg(test)]
mod tests;

pub use model::{TreeEntry, TreeItem, TreeModel};

use crate::{Step, VirtualList, interaction::ChildPress};
use gpui::*;

const CONTEXT: &str = "TreenTree";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
enum TreeAction {
    Move(Step),
    Left,
    Right,
    Toggle,
}

pub(super) fn bind_keys(cx: &mut App) {
    use TreeAction::*;
    let scope = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", Move(Step::Previous), scope),
        KeyBinding::new("down", Move(Step::Next), scope),
        KeyBinding::new("home", Move(Step::First), scope),
        KeyBinding::new("end", Move(Step::Last), scope),
        KeyBinding::new("left", Left, scope),
        KeyBinding::new("right", Right, scope),
        KeyBinding::new("enter", Toggle, scope),
        KeyBinding::new("space", Toggle, scope),
    ]);
}

/// Changes reported by stable node ID. Installing items and synchronizing selection are silent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    /// A user selected a different row.
    Selected(SharedString),
    /// A folder was opened directly or by revealing a descendant.
    Expanded(SharedString),
    /// A folder was closed.
    Collapsed(SharedString),
}

/// One persistent focus target and one GPUI viewport per tree.
pub struct TreeState {
    rows: TreeModel,
    // A preorder index stays valid across expansion and collapse, unlike a viewport index.
    selected: Option<usize>,
    focus: FocusHandle,
    press: ChildPress,
    list: VirtualList,
}

impl EventEmitter<TreeEvent> for TreeState {}

impl Focusable for TreeState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TreeState {
    /// Create an empty tree. Call [`crate::bind_keys`] at application startup.
    pub fn new(cx: &mut App) -> Self {
        Self::from_model(TreeModel::default(), cx)
    }

    /// Attach a prepared tree to a new focus target and viewport without rebuilding its index.
    pub fn from_model(model: TreeModel, cx: &mut App) -> Self {
        Self {
            rows: model,
            selected: None,
            focus: cx.focus_handle().tab_stop(true),
            press: ChildPress::default(),
            list: VirtualList::uniform(),
        }
    }

    /// Install the initial forest synchronously. For background preparation, see [`TreeModel`].
    pub fn items(mut self, items: Vec<TreeItem>) -> Self {
        self.rows.replace(items);
        self.selected = None;
        self
    }

    /// Replace the data and reset selection without emitting user events.
    pub fn set_items(&mut self, items: Vec<TreeItem>, cx: &mut Context<Self>) {
        self.rows.replace(items);
        self.selected = None;
        cx.notify();
    }

    /// Install a prepared tree, keeping the focus handle and viewport.
    /// Like [`Self::set_items`], this clears selection without emitting user events.
    pub fn set_model(&mut self, model: TreeModel, cx: &mut Context<Self>) {
        self.rows = model;
        self.selected = None;
        cx.notify();
    }

    /// Number of visible entries, including roots.
    pub fn len(&self) -> usize {
        self.rows.visible.len()
    }

    /// True if there are no roots.
    pub fn is_empty(&self) -> bool {
        self.rows.visible.is_empty()
    }

    /// A visible row by zero-based index.
    pub fn entry(&self, index: usize) -> Option<&TreeEntry> {
        self.rows.row(index)
    }

    /// Validate a hit captured before a possible model update or branch collapse.
    pub fn actionable_entry(&self, index: usize, id: &SharedString) -> Option<&TreeEntry> {
        self.entry(index)
            .filter(|entry| entry.item().id == *id && !entry.is_disabled())
    }

    /// Resolve a stable ID in the current visible projection.
    pub fn index_of(&self, id: &SharedString) -> Option<usize> {
        self.rows.index(self.rows.find(id)?)
    }

    /// The selected row, or none while its ancestor is folded.
    pub fn selected_index(&self) -> Option<usize> {
        self.rows.index(self.selected?)
    }

    /// Resolve selection and keyboard focus once for all rows of a render.
    pub fn selection(&self) -> Selection {
        let Some(node) = self.selected else {
            return Selection::default();
        };
        match self.rows.visible.binary_search(&node) {
            Ok(index) => Selection {
                selected: Some(index),
                active: Some(index),
            },
            Err(next) => {
                // The last visible node before a hidden subtree is the folded ancestor.
                let active = next.checked_sub(1).and_then(|index| {
                    if self.entry(index)?.is_disabled() {
                        self.rows.enabled_parent(index)
                    } else {
                        Some(index)
                    }
                });
                Selection { selected: None, active }
            }
        }
    }

    /// The selected row, or its nearest visible enabled ancestor after folding.
    pub fn active_index(&self) -> Option<usize> {
        self.selection().active
    }

    /// The selected visible entry.
    pub fn selected_entry(&self) -> Option<&TreeEntry> {
        self.entry(self.selected_index()?)
    }

    /// The selected visible node.
    pub fn selected_item(&self) -> Option<&TreeItem> {
        self.selected_entry().map(TreeEntry::item)
    }

    /// Synchronize a page-owned selection. Invalid or disabled rows clear it.
    pub fn set_selected_index(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.sync_selection(index.and_then(|i| self.rows.visible.get(i).copied()), cx);
    }

    /// Synchronize a page-owned ID without opening closed ancestors.
    pub fn set_selected_id(&mut self, id: Option<&SharedString>, cx: &mut Context<Self>) {
        self.sync_selection(id.and_then(|id| self.rows.find(id)), cx);
    }

    fn sync_selection(&mut self, node: Option<usize>, cx: &mut Context<Self>) {
        let node = node.filter(|&i| !self.rows.node(i).is_disabled());
        if self.selected != node {
            self.selected = node;
            cx.notify();
        }
    }

    /// Open the path to an item and select it without firing a selection event.
    pub fn set_selected_item(&mut self, item: Option<&TreeItem>, cx: &mut Context<Self>) {
        let index = item.and_then(|item| self.reveal_path(&item.id, cx));
        self.set_selected_index(index, cx);
    }

    /// Shared uniform viewport. GPUI constructs the visible rows and a measurement sample.
    pub fn scroll_handle(&self) -> &VirtualList {
        &self.list
    }

    /// Position an already visible row on the next render.
    pub fn scroll_to_item(&self, index: usize, strategy: ScrollStrategy) {
        self.list.scroll_to_item(index, strategy);
    }

    /// Open ancestors and bring the target into view, preserving selection.
    pub fn reveal_item(&mut self, id: &SharedString, strategy: ScrollStrategy, cx: &mut Context<Self>) {
        if let Some(index) = self.reveal_path(id, cx) {
            self.scroll_to_item(index, strategy);
            cx.notify();
        }
    }

    fn reveal_path(&mut self, id: &SharedString, cx: &mut Context<Self>) -> Option<usize> {
        let node = self.rows.find(id)?;
        if self.rows.node(node).is_disabled() {
            return None;
        }
        if let Some(index) = self.rows.index(node) {
            return Some(index);
        }
        let opened = self.rows.reveal(node);
        if !opened.is_empty() {
            for id in opened {
                cx.emit(TreeEvent::Expanded(id));
            }
            cx.notify();
        }
        self.rows.index(node)
    }

    /// Set the state of a visible folder. An idempotent request emits no event.
    pub fn set_expanded(&mut self, index: usize, expanded: bool, cx: &mut Context<Self>) {
        if let Some(id) = self.rows.set_expanded(index, expanded) {
            cx.emit(if expanded {
                TreeEvent::Expanded(id)
            } else {
                TreeEvent::Collapsed(id)
            });
            cx.notify();
        }
    }

    /// Focus the tree without changing the selection.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let node = self.rows.visible[index];
        let entry = self.rows.node(node);
        if self.selected != Some(node) && !entry.is_disabled() {
            self.selected = Some(node);
            cx.emit(TreeEvent::Selected(entry.item().id.clone()));
            cx.notify();
        }
    }

    fn move_to(&mut self, index: usize, cx: &mut Context<Self>) {
        self.select(index, cx);
        self.list.reveal(index);
        cx.notify();
    }

    fn command(&mut self, action: &TreeAction, window: &mut Window, cx: &mut Context<Self>) {
        // Embedded checkboxes and editors own their own activation keys.
        if !self.focus.is_focused(window) {
            cx.propagate();
            return;
        }
        let next = match (action, self.active_index()) {
            (TreeAction::Move(step), current) => step.cycle(self.len(), current, |i| {
                !self.rows.node(self.rows.visible[i]).is_disabled()
            }),
            (_, None) => None,
            (TreeAction::Toggle, Some(i)) => {
                let open = !self.rows.node(self.rows.visible[i]).is_expanded();
                self.set_expanded(i, open, cx);
                None
            }
            (TreeAction::Right, Some(i)) => {
                if self.rows.node(self.rows.visible[i]).is_expanded() {
                    self.rows.first_enabled_child(i)
                } else {
                    self.set_expanded(i, true, cx);
                    None
                }
            }
            (TreeAction::Left, Some(i)) => {
                if self.rows.node(self.rows.visible[i]).is_expanded() {
                    self.set_expanded(i, false, cx);
                    None
                } else {
                    self.rows.enabled_parent(i)
                }
            }
        };
        if let Some(index) = next {
            self.move_to(index, cx);
        }
    }
}

/// Toggle a folder independently of row selection. The row owns the accessibility actions.
pub fn disclosure(state: &Entity<TreeState>, entry: &TreeEntry) -> Stateful<Div> {
    if !entry.is_folder() || entry.is_disabled() {
        // The placeholder must not keep a press on the former button alive.
        return div().id("disclosure-placeholder");
    }
    let state = state.clone();
    let id = entry.item().id.clone();
    let open = !entry.is_expanded();
    div()
        .id("disclosure")
        .on_mouse_down(MouseButton::Left, crate::interaction::block_primary_press)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            state.update(cx, |tree, cx| {
                if let Some(index) = tree.index_of(&id) {
                    tree.set_expanded(index, open, cx);
                }
            });
        })
}

/// Attach the tree's focus scope, keyboard actions and accessibility role to a viewport.
pub fn root(state: &Entity<TreeState>, window: &mut Window, cx: &App) -> Stateful<Div> {
    let tree = state.read(cx);
    tree.press
        .bind(div().id(("tree", state.entity_id())))
        .role(Role::Tree)
        .track_focus(&tree.focus)
        .key_context(CONTEXT)
        .on_action(window.listener_for(state, TreeState::command))
}

/// The visible selection and keyboard target can differ when a branch is folded.
#[derive(Clone, Copy, Default)]
pub struct Selection {
    /// Selected entry if visible.
    pub selected: Option<usize>,
    /// Selected entry or its visible ancestor.
    pub active: Option<usize>,
}

impl Selection {
    /// Bind selection and active descendant independently, including a folded ancestor.
    pub fn row(&self, state: &Entity<TreeState>, index: usize, entry: &TreeEntry, toggle: bool) -> Stateful<Div> {
        let selected = self.selected == Some(index);
        let row = row(state, index, entry, selected, toggle);
        if !selected && self.active == Some(index) {
            row.aria_active_descendant()
        } else {
            row
        }
    }
}

/// Bind one visible entry. Child controls can consume their click before it reaches this row.
/// Use [Selection::row] to also expose the ancestor of a hidden selection.
/// Finish with [crate::control_root] if the entry can become disabled during a click.
pub fn row(state: &Entity<TreeState>, index: usize, entry: &TreeEntry, selected: bool, toggle: bool) -> Stateful<Div> {
    let id = entry.item().id.clone();
    let mut row = div()
        .id(id.clone())
        .role(Role::TreeItem)
        .aria_label(entry.item().label.clone())
        .aria_level(entry.depth() + 1)
        .aria_position_in_set(entry.position)
        .aria_size_of_set(entry.siblings)
        .aria_selected(selected);
    if selected {
        row = row.aria_active_descendant();
    }
    if entry.is_folder() {
        row = row.aria_expanded(entry.is_expanded());
    }
    if entry.is_disabled() {
        return row.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
    }
    let state = state.clone();
    let change = move |state: &Entity<TreeState>, expand: Option<bool>, window: &mut Window, cx: &mut App| {
        state.update(cx, |s, cx| {
            let Some(entry) = s.actionable_entry(index, &id) else {
                return;
            };
            let expanded = entry.is_expanded();
            if let Some(open) = expand {
                s.set_expanded(index, open, cx);
            } else {
                s.focus(window, cx);
                s.select(index, cx);
                if toggle {
                    s.set_expanded(index, !expanded, cx);
                }
            }
        });
    };
    if entry.is_folder() {
        let open = !entry.is_expanded();
        let action = if open {
            AccessibleAction::Expand
        } else {
            AccessibleAction::Collapse
        };
        let change = change.clone();
        let target = state.clone();
        row = row.on_a11y_action(action, move |_, w, cx| change(&target, Some(open), w, cx));
    }
    row.on_click(move |event, w, cx| {
        if !state.read(cx).press.claimed(event) {
            change(&state, None, w, cx);
        }
    })
}
