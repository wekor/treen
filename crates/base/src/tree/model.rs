//! Store each node once in preorder. A collapsed branch can be skipped in one step.
//! The viewport and its cursor are projections of this store, never copies of subtrees.

use gpui::SharedString;
use std::collections::HashMap;

/// A node supplied by the caller. IDs must be unique across the whole tree.
#[derive(Debug, Clone)]
pub struct TreeItem {
    /// Stable identity, independent of the row's position.
    pub id: SharedString,
    /// Accessible name and default text.
    pub label: SharedString,
    children: Vec<Self>,
    folder: bool,
    expanded: bool,
    disabled: bool,
}

impl TreeItem {
    /// A leaf by default.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
            folder: false,
            expanded: false,
            disabled: false,
        }
    }

    /// Append one child, preserving sibling order.
    pub fn child(mut self, item: Self) -> Self {
        self.children.push(item);
        self
    }

    /// Append a group of children. Repeated calls concatenate groups.
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children.extend(children);
        self
    }

    /// Allow an empty folder to receive expansion requests.
    pub fn folder(mut self, folder: bool) -> Self {
        self.folder = folder;
        self
    }

    /// Set the initial expansion when installing the tree.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Exclude this node from pointer and keyboard interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// True for a declared folder or a node with children.
    pub fn is_folder(&self) -> bool {
        self.folder || !self.children.is_empty()
    }

    /// Whether children of this folder are shown when it is visible.
    pub fn is_expanded(&self) -> bool {
        self.is_folder() && self.expanded
    }

    /// Whether this node is unavailable.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Metadata for one row. Cloning an entry never clones its descendants.
#[derive(Debug, Clone)]
pub struct TreeEntry {
    item: TreeItem,
    parent: Option<usize>,
    after: usize,
    depth: usize,
    pub(super) position: usize,
    pub(super) siblings: usize,
}

impl TreeEntry {
    /// The node represented by the row.
    pub fn item(&self) -> &TreeItem {
        &self.item
    }

    /// Number of ancestors, starting at zero for a root.
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Whether this row has no parent.
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    /// Whether this row represents a folder.
    pub fn is_folder(&self) -> bool {
        self.item.is_folder()
    }

    /// Whether this folder is open.
    pub fn is_expanded(&self) -> bool {
        self.item.is_expanded()
    }

    /// Whether this row is unavailable.
    pub fn is_disabled(&self) -> bool {
        self.item.is_disabled()
    }
}

#[derive(Default)]
pub(super) struct Rows {
    nodes: Vec<TreeEntry>,
    by_id: HashMap<SharedString, usize>,
    // Sorted preorder indices give us both O(1) viewport lookup and binary search by node.
    pub(super) visible: Vec<usize>,
}

impl Rows {
    pub(super) fn new(items: Vec<TreeItem>) -> Self {
        let mut rows = Self::default();
        let count = items.len();
        rows.nodes.reserve(count);
        rows.by_id.reserve(count);
        // Consume the builders iteratively, including deeply nested imported directories.
        let mut stack = vec![(None::<usize>, count, items.into_iter())];
        while let Some((parent, siblings, children)) = stack.last_mut() {
            let Some(mut item) = children.next() else {
                if let Some(parent) = *parent {
                    rows.nodes[parent].after = rows.nodes.len();
                }
                stack.pop();
                continue;
            };
            let index = rows.nodes.len();
            rows.by_id.entry(item.id.clone()).or_insert(index);
            let branch = std::mem::take(&mut item.children);
            item.folder |= !branch.is_empty();
            rows.nodes.push(TreeEntry {
                item,
                parent: *parent,
                after: index + 1,
                depth: parent.map_or(0, |i| rows.nodes[i].depth + 1),
                position: *siblings - children.len(),
                siblings: *siblings,
            });
            if !branch.is_empty() {
                stack.push((Some(index), branch.len(), branch.into_iter()));
            }
        }
        rows.visible.extend(visible_in(&rows.nodes, 0, rows.nodes.len()));
        rows
    }

    pub(super) fn node(&self, index: usize) -> &TreeEntry {
        &self.nodes[index]
    }

    pub(super) fn find(&self, id: &SharedString) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub(super) fn index(&self, node: usize) -> Option<usize> {
        self.visible.binary_search(&node).ok()
    }

    pub(super) fn row(&self, index: usize) -> Option<&TreeEntry> {
        self.visible.get(index).map(|&node| self.node(node))
    }

    pub(super) fn enabled_parent(&self, index: usize) -> Option<usize> {
        let mut node = self.row(index)?.parent?;
        while self.nodes[node].is_disabled() {
            node = self.nodes[node].parent?;
        }
        self.index(node)
    }

    pub(super) fn first_enabled_child(&self, index: usize) -> Option<usize> {
        let node = self.visible[index];
        let mut child = node + 1;
        while child < self.nodes[node].after {
            if !self.nodes[child].is_disabled() {
                return self.index(child);
            }
            child = self.nodes[child].after;
        }
        None
    }

    /// The suffix only moves once, even if a reveal opens several nested folders.
    fn insert_descendants(&mut self, index: usize) {
        let node = self.visible[index];
        let children = visible_in(&self.nodes, node + 1, self.nodes[node].after);
        self.visible.splice(index + 1..index + 1, children);
    }

    pub(super) fn set_expanded(&mut self, index: usize, expanded: bool) -> Option<SharedString> {
        let node = *self.visible.get(index)?;
        let entry = &mut self.nodes[node];
        if entry.is_disabled() || !entry.is_folder() || entry.is_expanded() == expanded {
            return None;
        }
        entry.item.expanded = expanded;
        let id = entry.item.id.clone();
        if expanded {
            self.insert_descendants(index);
        } else {
            let end = self.visible.partition_point(|&i| i < entry.after);
            self.visible.drain(index + 1..end);
        }
        Some(id)
    }

    /// Return newly opened ancestors in root-to-leaf order. An unreachable target changes nothing.
    pub(super) fn reveal(&mut self, node: usize) -> Vec<SharedString> {
        let mut closed = Vec::new();
        let mut parent = self.nodes[node].parent;
        while let Some(i) = parent {
            let entry = &self.nodes[i];
            if !entry.is_expanded() {
                if entry.is_disabled() {
                    return Vec::new();
                }
                closed.push(i);
            }
            parent = entry.parent;
        }
        let Some(index) = closed.last().and_then(|&i| self.index(i)) else {
            return Vec::new();
        };
        let opened = closed
            .into_iter()
            .rev()
            .map(|i| {
                self.nodes[i].item.expanded = true;
                self.nodes[i].item.id.clone()
            })
            .collect();
        self.insert_descendants(index);
        opened
    }
}

fn visible_in(nodes: &[TreeEntry], mut next: usize, end: usize) -> impl Iterator<Item = usize> + '_ {
    std::iter::from_fn(move || {
        if next >= end {
            return None;
        }
        let index = next;
        let entry = &nodes[index];
        next = if entry.is_expanded() { index + 1 } else { entry.after };
        Some(index)
    })
}
