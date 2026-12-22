//! Propagate a field label to a nested control during GPUI layout.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use gpui::*;

use treen_base::ControlState;

/// Only control layout inherits this data. A nested field replaces the entire scope.
#[derive(Clone, Default)]
pub(crate) struct FieldInfo {
    pub name: Option<SharedString>,
    pub description: Option<SharedString>,
    pub state: ControlState,
    pub(super) target: Option<Rc<OnceCell<WeakFocusHandle>>>,
}

thread_local! {
    static FIELD: RefCell<FieldInfo> = RefCell::default();
}

/// A plain field label focuses the first enabled control in its own layout scope.
pub(crate) fn register_focus(focus: &FocusHandle) {
    FIELD.with_borrow(|field| {
        if let Some(target) = &field.target {
            target.get_or_init(|| focus.downgrade());
        }
    });
}

pub(crate) fn control_name() -> Option<SharedString> {
    FIELD.with_borrow(|field| field.name.clone())
}

pub(crate) fn control_state(invalid: bool, disabled: bool, read_only: bool) -> ControlState {
    FIELD.with_borrow(|field| ControlState {
        invalid: field.state.invalid || invalid,
        required: field.state.required,
        disabled,
        read_only,
    })
}

pub(crate) fn describe<E: StatefulInteractiveElement>(element: E) -> E {
    match FIELD.with_borrow(|field| field.description.clone()) {
        Some(text) => element.aria_description(text),
        None => element,
    }
}

/// The editor applies these flags together with its numeric attributes.
pub(crate) fn feedback<E: StatefulInteractiveElement>(element: E, state: ControlState) -> E {
    let element = describe(element);
    if state == ControlState::default() {
        element
    } else {
        element.a11y_synthetic_children(move |tree| state.apply(tree.parent_node()))
    }
}

struct FieldScope(FieldInfo);

impl FieldScope {
    fn enter(info: FieldInfo) -> Self {
        Self(FIELD.replace(info))
    }
}

impl Drop for FieldScope {
    fn drop(&mut self) {
        FIELD.replace(std::mem::take(&mut self.0));
    }
}

pub(super) struct FieldControl {
    pub(super) info: FieldInfo,
    pub(super) inner: AnyElement,
}

impl Element for FieldControl {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let _scope = FieldScope::enter(std::mem::take(&mut self.info));
        (self.inner.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlState, FieldInfo, FieldScope, control_name, control_state};

    #[test]
    fn field_names_do_not_escape_their_layout_scope() {
        assert_eq!(control_name(), None);
        {
            let _outer = FieldScope::enter(FieldInfo {
                name: Some("Company".into()),
                state: ControlState {
                    invalid: true,
                    required: true,
                    ..Default::default()
                },
                ..Default::default()
            });
            {
                let _inner = FieldScope::enter(FieldInfo {
                    name: Some("Address".into()),
                    ..Default::default()
                });
                assert_eq!(control_name().as_deref(), Some("Address"));
                assert_eq!(control_state(false, false, false), ControlState::default());
            }
            assert_eq!(control_name().as_deref(), Some("Company"));
            assert!(control_state(false, false, false).invalid);
            assert!(control_state(false, false, false).required);
            let _unnamed = FieldScope::enter(FieldInfo::default());
            assert_eq!(control_name(), None);
        }
        assert_eq!(control_name(), None);
    }
}
