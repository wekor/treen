//! Progress through an ordered list, optionally with a button for each destination.

use gpui::{Div, ElementId, InteractiveElement, Role, Stateful, StatefulInteractiveElement, div};
use std::cmp::Ordering;

/// Progress state independent of the marker style and translated description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    /// A step before the current position.
    Completed,
    /// The step at the current position.
    Current,
    /// Failure takes precedence at any position.
    Failed,
    /// A later step.
    Upcoming,
}

impl StepStatus {
    /// Resolve a zero-based step. A position past the end completes all successful steps.
    pub fn at(index: usize, current: usize, failed: bool) -> Self {
        if failed {
            return Self::Failed;
        }
        match index.cmp(&current) {
            Ordering::Less => Self::Completed,
            Ordering::Equal => Self::Current,
            Ordering::Greater => Self::Upcoming,
        }
    }
}

/// Selectable steps are independent buttons. Read-only steps form an ordered list.
pub fn root(id: impl Into<ElementId>, interactive: bool) -> Stateful<Div> {
    div().id(id).role(if interactive { Role::Group } else { Role::List })
}

/// Expose the position of a read-only step without creating a focus stop.
pub fn list_item(entry: Stateful<Div>, index: usize, count: usize) -> Stateful<Div> {
    entry
        .role(Role::ListItem)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(count)
}

#[cfg(test)]
mod tests {
    use super::StepStatus;

    #[test]
    fn failure_takes_priority_even_when_the_current_index_passes_the_last_step() {
        assert_eq!(StepStatus::at(0, usize::MAX, false), StepStatus::Completed);
        assert_eq!(StepStatus::at(1, 1, false), StepStatus::Current);
        assert_eq!(StepStatus::at(1, 0, false), StepStatus::Upcoming);
        for current in [0, 1, usize::MAX] {
            assert_eq!(StepStatus::at(1, current, true), StepStatus::Failed);
        }
    }
}
