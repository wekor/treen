//! Hierarchical destinations share a single tab stop and scroll handle with the rest of the list.

use super::{NavigationItem, NavigationRow, list::List};
use crate::{
    LayoutDirection, OnToggle, Pressable, Step, control_root,
    interaction::{ArrowKeys, FocusTarget, block_primary_press, focus_on_press, stored_focus},
};
use gpui::*;
use std::rc::Rc;

/// Children and expansion policy of a navigation destination.
#[derive(Clone)]
pub struct NavigationBranch<T> {
    /// Direct children in display order.
    pub children: Vec<T>,
    /// Initial value when the host does not supply an expanded state.
    pub default_expanded: bool,
    /// An explicit value leaves the decision to the host.
    pub expanded: Option<bool>,
    /// Receive the requested state for pointer, keyboard and accessible actions.
    pub on_change: Option<OnToggle>,
}

impl<T> Default for NavigationBranch<T> {
    fn default() -> Self {
        Self {
            children: Vec::new(),
            default_expanded: false,
            expanded: None,
            on_change: None,
        }
    }
}

impl<T> NavigationBranch<T> {
    fn resolve(
        &self,
        id: &ElementId,
        interactive: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> (bool, Option<OnToggle>) {
        if let Some(open) = self.expanded {
            return (open, self.on_change.clone().filter(|_| interactive));
        }
        let state = window.use_keyed_state(id.clone(), cx, |_, _| self.default_expanded);
        let open = *state.read(cx);
        if !interactive {
            return (open, None);
        }
        let change = self.on_change.clone();
        let toggle = move |next: &bool, w: &mut Window, cx: &mut App| {
            state.update(cx, |value, cx| {
                *value = *next;
                cx.notify();
            });
            if let Some(change) = &change {
                change(next, w, cx);
            }
        };
        (open, Some(Rc::new(toggle)))
    }
}

/// Presentation and actions for one visible tree item.
#[derive(Default)]
pub struct NavigationLevel {
    /// Number of ancestors, starting at zero for roots.
    pub depth: usize,
    /// Whether the branch is open. Leaves and root-only shortcuts have no disclosure.
    pub expanded: Option<bool>,
    /// A closed branch can highlight the path without claiming to be the current page.
    pub hidden_active: bool,
    change: Option<OnToggle>,
    focus: Option<FocusHandle>,
    parent: Option<usize>,
    child: Option<usize>,
    position: usize,
    siblings: usize,
}

impl NavigationLevel {
    /// Make the whole row toggle its children when it has no separate destination.
    pub fn toggle_on_click(&self, button: Pressable) -> Pressable {
        let (Some(open), Some(change)) = (self.expanded, self.change.clone()) else {
            return button;
        };
        button.on_click(move |_, w, cx| change(&!open, w, cx))
    }

    /// Bind an inner pointer target that toggles the branch without activating its destination.
    /// The tree item itself owns focus and accessible expansion actions.
    pub fn disclosure(&self, caret: Stateful<Div>) -> AnyElement {
        let (Some(open), Some(change), Some(focus)) = (self.expanded, self.change.clone(), self.focus.clone()) else {
            return control_root(caret.on_mouse_down(MouseButton::Left, block_primary_press), true);
        };
        // Claim the press before the row can arm a click, including a release over the label.
        caret
            .on_mouse_down(MouseButton::Left, focus_on_press(focus))
            .on_click(move |_, w, cx| {
                cx.stop_propagation();
                change(&!open, w, cx);
            })
            .into_any_element()
    }

    fn bind(&self, mut button: Pressable, targets: &[FocusTarget]) -> Pressable {
        button = button
            .role(Role::TreeItem)
            .aria_level(self.depth + 1)
            .aria_position_in_set(self.position)
            .aria_size_of_set(self.siblings);
        if let Some(open) = self.expanded {
            button = button.aria_expanded(open);
            if let Some(change) = self.change.clone() {
                let action = if open {
                    AccessibleAction::Collapse
                } else {
                    AccessibleAction::Expand
                };
                button = button.on_a11y_action(action, move |_, w, cx| change(&!open, w, cx));
            }
        }
        let parent = self.parent.map(|i| targets[i].focus.clone());
        let child = self.child.map(|i| targets[i].focus.clone());
        let expanded = self.expanded;
        let change = self.change.clone();
        button.on_key_down(move |event, window, cx| {
            let next = match ArrowKeys::Horizontal.step_in(event, window, LayoutDirection::global(cx)) {
                Some(Step::Next) => true,
                Some(Step::Previous) => false,
                _ => return,
            };
            if expanded == Some(!next) {
                let Some(change) = &change else { return };
                change(&next, window, cx);
            } else if let Some(target) = if next { &child } else { &parent } {
                target.focus(window, cx);
            } else {
                return;
            }
            window.prevent_default();
            cx.stop_propagation();
        })
    }
}

/// A mixed list whose items can have nested destinations. All levels share the
/// same ID space. Headings and custom rows retain their own keyboard behavior.
pub struct NavigationTree<T, C> {
    /// Top-level items, headings and custom content.
    pub rows: Vec<NavigationRow<T, C>>,
    /// Temporarily hide all descendants without changing any expansion state.
    pub roots_only: bool,
    /// Take the children and expansion settings out of a row before rendering it.
    pub take_branch: fn(&mut T) -> Option<Box<NavigationBranch<T>>>,
}

/// A navigation viewport and its focus-bound rows, ready for section styling.
pub struct NavigationLayout {
    /// Add the rows to this viewport in their original order.
    pub root: Stateful<Div>,
    /// One element per scroll index, including headings and custom content.
    pub rows: Vec<AnyElement>,
    /// Each input row starts at this visible index. The final entry is the end
    /// of the last subtree, so a range can include all expanded descendants.
    pub offsets: Vec<usize>,
}

impl<T: AsRef<NavigationItem>, C> NavigationTree<T, C> {
    /// Draw only visible rows. Horizontal arrows expand, enter, collapse or return
    /// to an enabled ancestor. Vertical movement follows visible display order.
    pub fn render(
        self,
        id: ElementId,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut App,
        mut button: impl FnMut(T, &NavigationLevel, &App) -> Pressable,
        other: impl FnMut(usize, C, Option<usize>, &App) -> AnyElement,
    ) -> NavigationLayout {
        let mut list = List::new(self.rows.len());
        let mut offsets = Vec::with_capacity(self.rows.len() + 1);
        let mut levels: Vec<NavigationLevel> = Vec::new();
        let roots = self
            .rows
            .iter()
            .filter(|row| matches!(row, NavigationRow::Item(_)))
            .count();
        let mut position = 0;
        let mut is_tree = false;
        let mut stack = Vec::new();
        window.with_id(id.clone(), |window| {
            for row in self.rows {
                offsets.push(list.rows.len());
                let item = match row {
                    NavigationRow::Other(content) => {
                        list.rows.push(NavigationRow::Other(content));
                        continue;
                    }
                    NavigationRow::Item(item) => item,
                };
                position += 1;
                stack.push((item, None::<usize>, false, position, roots));
                while let Some((mut view, parent, hidden, position, siblings)) = stack.pop() {
                    let branch = (self.take_branch)(&mut view).filter(|b| !b.children.is_empty());
                    let item = view.as_ref();
                    let focus = stored_focus(&item.id, window, cx);
                    let mut level = NavigationLevel {
                        position,
                        siblings,
                        ..Default::default()
                    };
                    if let Some(p) = parent {
                        level.depth = levels[p].depth + 1;
                        level.parent = if list.targets[p].disabled {
                            levels[p].parent
                        } else {
                            Some(p)
                        };
                        if hidden {
                            if item.active {
                                levels[p].hidden_active = true;
                                if let Some(i) = level.parent {
                                    list.entry.active.get_or_insert(list.targets[i].index);
                                }
                            }
                            if focus.is_focused(window) {
                                if let Some(i) = level.parent {
                                    list.targets[i].focus.focus(window, cx);
                                    list.entry.focused = Some(list.targets[i].index);
                                } else {
                                    window.blur(cx);
                                }
                            }
                        } else if !item.disabled {
                            let index = levels.len();
                            levels[p].child.get_or_insert(index);
                        }
                    }
                    if let Some(branch) = branch {
                        is_tree = true;
                        // Resolve even a hidden branch so folding its parent preserves its own state.
                        let visible = !hidden && !self.roots_only;
                        let (open, change) = branch.resolve(&item.id, visible && !item.disabled, window, cx);
                        level.expanded = visible.then_some(open);
                        level.focus = change.as_ref().map(|_| focus.clone());
                        level.change = change;
                        let ancestor = if hidden { parent } else { Some(levels.len()) };
                        let hide = hidden || self.roots_only || !open;
                        let count = branch.children.len();
                        for (i, child) in branch.children.into_iter().enumerate().rev() {
                            stack.push((child, ancestor, hide, i + 1, count));
                        }
                    }
                    if !hidden {
                        list.push(view, focus, window);
                        levels.push(level);
                    }
                }
            }
        });
        offsets.push(list.rows.len());
        let (root, rows) = list.render(
            id,
            scroll,
            window,
            cx,
            |view, i, targets| {
                let row = button(view, &levels[i], cx);
                if is_tree { levels[i].bind(row, targets) } else { row }
            },
            other,
        );
        let root = if is_tree { root.role(Role::Tree) } else { root };
        NavigationLayout { root, rows, offsets }
    }
}
