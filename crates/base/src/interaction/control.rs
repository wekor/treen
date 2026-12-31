use gpui::*;
use std::rc::Rc;

use super::{pressable::Pressable, tooltip::PointerSource, tooltip_group::Trigger};

pub(super) enum PointerTooltip {
    Standalone(PointerSource),
    Shared(Rc<Trigger>),
}

/// Interaction and validation flags shared by fields and their accessible nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlState {
    /// Exclude the control from user interaction.
    pub disabled: bool,
    /// Allow focus, navigation and selection without edits.
    pub read_only: bool,
    /// The form requires a value.
    pub required: bool,
    /// The current value failed validation.
    pub invalid: bool,
}

impl From<bool> for ControlState {
    fn from(disabled: bool) -> Self {
        Self {
            disabled,
            ..Default::default()
        }
    }
}

impl ControlState {
    /// Set all relevant flags on the same node as the control's role and value.
    pub fn apply(self, node: &mut accesskit::Node) {
        if self.disabled {
            node.set_disabled();
        }
        if self.read_only {
            node.set_read_only();
        }
        if self.required {
            node.set_required();
        }
        if self.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
    }
}

// Disabled buttons and combo boxes must not start a click on their parent row.
pub(crate) fn block_primary_press(_: &MouseDownEvent, window: &mut Window, cx: &mut App) {
    window.prevent_default();
    cx.stop_propagation();
}

/// Finish a non-scrolling click target. Attach click listeners only when enabled.
/// Disabling resets GPUI's interaction state once, including unfinished presses,
/// and marks the existing accessible node without replacing its callback or ID.
///
/// Use a stable ID and an explicit focus handle for focusable targets.
/// [`crate::Pressable`] already handles this for its own root.
///
/// ```
/// use gpui::{AnyElement, ParentElement};
/// use treen_base::{calendar::Calendar, control_root};
///
/// fn first_cell(grid: &Calendar) -> Option<AnyElement> {
///     let date = grid.date_at(0)?;
///     let (cell, enabled) = grid.cell_with_enabled(date, 0, || date.to_string().into());
///     Some(control_root(cell.child(date.to_string()), !enabled))
/// }
/// ```
pub fn control_root(root: Stateful<Div>, disabled: bool) -> AnyElement {
    if disabled {
        Control {
            root: Root::Bound(root),
            disabled,
            tooltip: None,
        }
        .into_any()
    } else {
        root.into_any_element()
    }
}

// GPUI asks for the ID before layout. Bind once it has built the full path,
// then keep the same div for hit testing, accessibility and painting.
enum Root {
    Pending(Option<Pressable>),
    Bound(Stateful<Div>),
}

pub(super) struct Control {
    root: Root,
    disabled: bool,
    tooltip: Option<PointerTooltip>,
}

impl Control {
    pub(super) fn pressable(button: Pressable) -> Self {
        Self {
            disabled: button.is_disabled(),
            root: Root::Pending(Some(button)),
            tooltip: None,
        }
    }

    fn root(&self) -> &Stateful<Div> {
        match &self.root {
            Root::Pending(button) => &button.as_ref().expect("pending pressable").root,
            Root::Bound(root) => root,
        }
    }

    fn bound(&mut self) -> &mut Stateful<Div> {
        let Root::Bound(root) = &mut self.root else {
            unreachable!("control requested before layout")
        };
        root
    }
}

impl Element for Control {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(self.root())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.root().source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Reuse GPUI's element path for focus, nested presses and tooltip timing.
        if let Root::Pending(button) = &mut self.root {
            let button = button.take().expect("pending pressable");
            let (root, tooltip) = button.bind(id.expect("pressable must have an ID"), window, cx);
            self.root = Root::Bound(root);
            self.tooltip = tooltip;
        }
        if self.disabled
            && let Some(id) = id
        {
            // Removing a GPUI click listener leaves its pending mouse/key press
            // in the div. Reset once on entry so later frames can show tooltips.
            struct Disabled;
            window.with_element_state(id, |previous: Option<Disabled>, window| {
                if previous.is_none() {
                    window.with_element_state::<InteractiveElementState, _>(id, |_, _| ((), Default::default()));
                }
                ((), Disabled)
            });
        }
        self.bound().request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hit = self.bound().prepaint(id, inspector, bounds, layout, window, cx);
        match &self.tooltip {
            Some(PointerTooltip::Standalone(source)) => source.track(hit.as_ref().map(|hit| hit.id)),
            Some(PointerTooltip::Shared(trigger)) => {
                if let Some(hit) = &hit {
                    trigger.track(hit, window);
                }
            }
            None => {}
        }
        hit
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(PointerTooltip::Shared(trigger)) = self.tooltip.take()
            && let Some(hit) = prepaint.as_ref()
        {
            trigger.listen(hit, window);
        }
        self.bound().paint(id, inspector, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.root().a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.root().write_a11y_info(node);
        if self.disabled {
            node.set_disabled();
        }
    }

    fn a11y_synthetic_children(&mut self, prepaint: &mut Self::PrepaintState, tree: &mut A11ySubtreeBuilder) {
        Element::a11y_synthetic_children(self.bound(), prepaint, tree);
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlState, accesskit};

    #[test]
    fn read_only_is_independent_of_disabled_and_validation() {
        let mut node = accesskit::Node::new(accesskit::Role::TextInput);
        ControlState {
            disabled: false,
            read_only: true,
            required: true,
            invalid: true,
        }
        .apply(&mut node);
        assert!(!node.is_disabled());
        assert!(node.is_read_only());
        assert!(node.is_required());
        assert_eq!(node.invalid(), Some(accesskit::Invalid::True));
    }
}
