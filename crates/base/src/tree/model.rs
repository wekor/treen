//! Store each node once in preorder. A collapsed branch can be skipped in one step.
//! The viewport and its cursor are projections of this store, never copies of subtrees.

use gpui::SharedString;
use hashbrown::{DefaultHashBuilder, HashTable};
use std::hash::BuildHasher;
use std::num::NonZeroUsize;

/// A node supplied by the caller. IDs must be unique across the whole tree.
#[derive(Debug, Clone)]
pub struct TreeItem {
    /// Stable identity, independent of the row's position.
    pub id: SharedString,
    /// Accessible name and default text.
    pub label: SharedString,
    children: Option<Box<Children>>,
    folder: bool,
    expanded: bool,
    disabled: bool,
}

// Only builders with children own a collection. Accumulate its size while
// accepting items so installation doesn't need a second walk of the forest.
#[derive(Debug, Clone, Default)]
struct Children {
    items: Vec<TreeItem>,
    counts: Counts,
}

#[derive(Debug, Clone, Copy, Default)]
struct Counts {
    total: usize,
    shown: usize,
}

impl Counts {
    fn include(&mut self, item: &TreeItem) {
        self.total += 1;
        self.shown += 1;
        if let Some(children) = &item.children {
            self.total += children.counts.total;
            if item.expanded {
                self.shown += children.counts.shown;
            }
        }
    }
}

impl TreeItem {
    /// A leaf by default.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: None,
            folder: false,
            expanded: false,
            disabled: false,
        }
    }

    /// Append one child, preserving sibling order.
    pub fn child(self, item: Self) -> Self {
        self.children([item])
    }

    /// Append a group of children. Repeated calls concatenate groups.
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        let mut children = children.into_iter().peekable();
        if children.peek().is_some() {
            let branch = self.children.get_or_insert_default();
            branch
                .items
                .extend(children.inspect(|item| branch.counts.include(item)));
        }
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
        self.folder || self.children.is_some()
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
    // A one-based position lets roots use None without an extra word per row.
    parent: Option<NonZeroUsize>,
    after: usize,
    depth: usize,
    pub(super) position: usize,
    pub(super) siblings: usize,
}

impl TreeEntry {
    fn parent_index(&self) -> Option<usize> {
        self.parent.map(|position| position.get() - 1)
    }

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

/// An owned tree with its ID index and initial visible rows, independent of a window.
///
/// For large trees, build the items and this model together on a background
/// executor. Move the result into [`TreeState::from_model`](super::TreeState::from_model)
/// or [`TreeState::set_model`](super::TreeState::set_model) on the UI thread.
#[derive(Default)]
pub struct TreeModel {
    nodes: Vec<TreeEntry>,
    // Nodes own their immutable IDs. Only the preorder index belongs in each bucket.
    by_id: HashTable<usize>,
    hash_builder: DefaultHashBuilder,
    // Sorted preorder indices give us both O(1) viewport lookup and binary search by node.
    pub(super) visible: Vec<usize>,
}

impl TreeModel {
    /// Index all nodes, including descendants of collapsed folders, in display order.
    pub fn new(items: Vec<TreeItem>) -> Self {
        let mut rows = Self::default();
        rows.replace(items);
        rows
    }

    fn reset(&mut self, Counts { total, shown }: Counts) {
        // Keep capacity across similar refreshes, but release oversized buffers
        // when switching to a smaller forest or folding most of its branches.
        fn reset_rows<T>(rows: &mut Vec<T>, count: usize) {
            if count < rows.capacity() / 2 {
                *rows = Vec::with_capacity(count);
            } else {
                rows.clear();
                rows.reserve(count);
            }
        }

        reset_rows(&mut self.nodes, total);
        reset_rows(&mut self.visible, shown);
        let capacity = self.by_id.capacity();
        if total > capacity || total < capacity / 2 {
            self.by_id = HashTable::with_capacity(total);
        } else {
            self.by_id.clear();
        }
    }

    pub(super) fn replace(&mut self, items: Vec<TreeItem>) {
        if items.is_empty() {
            *self = Self::default();
            return;
        }
        let mut counts = Counts::default();
        for item in &items {
            counts.include(item);
        }
        self.reset(counts);

        // Consume the builders iteratively, including deeply nested imported directories.
        let mut stack = vec![(None, items.len(), items.into_iter())];
        while let Some((parent, siblings, children)) = stack.last_mut() {
            let Some(mut item) = children.next() else {
                stack.pop();
                continue;
            };
            let index = self.nodes.len();
            let branch = item.children.take();
            item.folder |= branch.is_some();
            let hash = self.hash_builder.hash_one(&item.id);
            self.nodes.push(TreeEntry {
                item,
                parent: *parent,
                after: index + 1 + branch.as_ref().map_or(0, |b| b.counts.total),
                position: *siblings - children.len(),
                siblings: *siblings,
                depth: stack.len() - 1,
            });
            // IDs are unique across the forest. Index the item while it is
            // already in hand, including when a closed ancestor hides it.
            self.by_id
                .insert_unique(hash, index, |&i| self.hash_builder.hash_one(&self.nodes[i].item.id));
            if let Some(branch) = branch {
                stack.push((
                    NonZeroUsize::new(self.nodes.len()),
                    branch.items.len(),
                    branch.items.into_iter(),
                ));
            }
        }
        debug_assert_eq!(self.nodes.len(), counts.total);
        if counts.total == counts.shown {
            self.visible.extend(0..counts.total);
        } else {
            self.visible.extend(visible_in(&self.nodes, 0, self.nodes.len()));
        }
        debug_assert_eq!(self.visible.len(), counts.shown);
    }

    pub(super) fn node(&self, index: usize) -> &TreeEntry {
        &self.nodes[index]
    }

    pub(super) fn find(&self, id: &SharedString) -> Option<usize> {
        self.by_id
            .find(self.hash_builder.hash_one(id), |&i| self.nodes[i].item.id == *id)
            .copied()
    }

    pub(super) fn index(&self, node: usize) -> Option<usize> {
        self.visible.binary_search(&node).ok()
    }

    pub(super) fn row(&self, index: usize) -> Option<&TreeEntry> {
        self.visible.get(index).map(|&node| self.node(node))
    }

    pub(super) fn enabled_parent(&self, index: usize) -> Option<usize> {
        let mut node = self.row(index)?.parent_index()?;
        while self.nodes[node].is_disabled() {
            node = self.nodes[node].parent_index()?;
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
        let mut parent = self.nodes[node].parent_index();
        while let Some(i) = parent {
            let entry = &self.nodes[i];
            if !entry.is_expanded() {
                if entry.is_disabled() {
                    return Vec::new();
                }
                closed.push(i);
            }
            parent = entry.parent_index();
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
