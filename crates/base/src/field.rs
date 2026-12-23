//! Scope field labels, validation and focus to nested controls during GPUI layout.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use gpui::*;

use crate::ControlState;

/// Only control layout inherits this data. A nested field replaces the entire scope.
#[derive(Default)]
pub struct FieldInfo {
    name: Option<SharedString>,
    description: Option<SharedString>,
    state: ControlState,
    target: Option<Rc<OnceCell<WeakFocusHandle>>>,
}

impl FieldInfo {
    /// Describe the controls in a field. Supply localized text from the view.
    pub fn new(name: Option<SharedString>, description: Option<SharedString>, state: ControlState) -> Self {
        Self {
            name,
            description,
            state,
            target: None,
        }
    }

    /// Attach an optional plain label before wrapping the field's controls.
    /// Custom interactive labels should handle their own clicks.
    pub fn bind_label(&mut self, label: Div) -> Div {
        let target = self.target.get_or_insert_with(Default::default).clone();
        label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if let Some(focus) = target.get().and_then(WeakFocusHandle::upgrade) {
                window.prevent_default();
                focus.focus(window, cx);
                cx.stop_propagation();
            }
        })
    }

    /// Scope the field's name, description and validation to the nested controls.
    /// The index distinguishes repeated labels in the same form.
    pub fn group(self, index: usize, controls: Div) -> impl IntoElement {
        let inner = if let Some(name) = self.name.clone() {
            let state = self.state;
            let mut group = controls
                .id((name.clone(), index))
                .role(Role::Group)
                .aria_label(name)
                .a11y_synthetic_children(move |tree| state.apply(tree.parent_node()));
            if let Some(text) = self.description.clone() {
                group = group.aria_description(text);
            }
            group.into_any_element()
        } else {
            controls.into_any_element()
        };
        FieldControl { info: self, inner }
    }
}

/// Give a nested popup editor its own label and focus scope.
pub fn outside_field(element: impl IntoElement) -> impl IntoElement {
    FieldControl {
        info: FieldInfo::default(),
        inner: element.into_any_element(),
    }
}

thread_local! {
    static FIELD: RefCell<FieldInfo> = RefCell::default();
}

/// A plain field label focuses the first enabled control in its own layout scope.
pub fn register_focus(focus: &FocusHandle) {
    FIELD.with_borrow(|field| {
        if let Some(target) = &field.target {
            target.get_or_init(|| focus.downgrade());
        }
    });
}

/// Inherited accessible name, used when a control has no explicit label.
pub fn control_name() -> Option<SharedString> {
    FIELD.with_borrow(|field| field.name.clone())
}

/// Combine local control flags with the enclosing field's validation state.
pub fn control_state(invalid: bool, disabled: bool, read_only: bool) -> ControlState {
    FIELD.with_borrow(|field| ControlState {
        invalid: field.state.invalid || invalid,
        required: field.state.required,
        disabled,
        read_only,
    })
}

/// Attach the enclosing field's help and validation text.
pub fn describe<E: StatefulInteractiveElement>(element: E) -> E {
    match FIELD.with_borrow(|field| field.description.clone()) {
        Some(text) => element.aria_description(text),
        None => element,
    }
}

/// Attach the description and control flags to the same accessible node.
pub fn feedback<E: StatefulInteractiveElement>(element: E, state: ControlState) -> E {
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

struct FieldControl {
    info: FieldInfo,
    inner: AnyElement,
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
