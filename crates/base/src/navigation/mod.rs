//! Destinations, tab order and selection for caller-owned content.

mod list;
mod pagination;
mod tabs;
#[cfg(test)]
mod tests;
mod tree;
mod typeahead;
mod virtual_navigation;

pub use list::{NavigationRow, navigation_list};
pub use pagination::{PageItem, Pagination};
pub use tabs::{OnTabSelect, TabList, TabListParts, TabSelection, tab_list, tab_list_with_ids, tab_panel};
pub use tree::{NavigationBranch, NavigationLayout, NavigationLevel, NavigationTree};
pub use typeahead::Typeahead;
pub use virtual_navigation::{virtual_navigation, virtual_navigation_view};

use crate::Pressable;
use gpui::{ElementId, StatefulInteractiveElement};

/// Mark the current page or location without changing the control's role or focus.
pub fn current_destination<E: StatefulInteractiveElement>(element: E, current: gpui::accesskit::AriaCurrent) -> E {
    element.a11y_synthetic_children(move |tree| tree.parent_node().set_aria_current(current))
}

/// A destination with a stable identity independent of its position or translated label.
#[derive(Clone)]
pub struct NavigationItem {
    id: ElementId,
    /// The destination currently displayed by the host.
    pub active: bool,
    /// Skip this destination during traversal and block activation.
    pub disabled: bool,
}

impl NavigationItem {
    /// Create a destination with an ID unique within its list.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            active: false,
            disabled: false,
        }
    }

    /// Build a standalone destination with its own Tab stop.
    pub fn control(self) -> Pressable {
        self.build(Pressable::new)
    }

    /// Build a destination that respects presses claimed by nested controls.
    pub fn container(self) -> Pressable {
        self.build(|id| Pressable::container(id, Default::default()))
    }

    fn build(self, create: impl FnOnce(ElementId) -> Pressable) -> Pressable {
        create(self.id).aria_selected(self.active).disabled(self.disabled)
    }
}

impl AsRef<NavigationItem> for NavigationItem {
    fn as_ref(&self) -> &NavigationItem {
        self
    }
}

#[derive(Default)]
struct Entry {
    first: Option<usize>,
    active: Option<usize>,
    focused: Option<usize>,
}

impl Entry {
    fn visit(&mut self, index: usize, item: &NavigationItem, focused: bool) {
        if item.disabled {
            return;
        }
        self.first.get_or_insert(index);
        if item.active {
            self.active.get_or_insert(index);
        }
        if focused {
            self.focused = Some(index);
        }
    }

    fn tab_stop(&self) -> Option<usize> {
        self.focused.or(self.active).or(self.first)
    }
}
