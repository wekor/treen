//! Accessible messages and progress. The owner supplies translated text and paints the content.

use gpui::prelude::FluentBuilder as _;
use gpui::*;

/// Keep the message on one node and leave its action independently focusable.
pub fn message(
    id: impl Into<ElementId>,
    title: Option<&SharedString>,
    message: &SharedString,
    live: accesskit::Live,
    window: &Window,
) -> Stateful<Div> {
    let role = if live == accesskit::Live::Assertive {
        Role::Alert
    } else {
        Role::Status
    };
    div().id(id).role(role).when(window.is_a11y_active(), |root| {
        let label = match title {
            Some(title) if message.is_empty() => title.clone(),
            Some(title) => format!("{title}\n{message}").into(),
            None => message.clone(),
        };
        root.aria_label(label)
            .a11y_synthetic_children(move |tree| tree.parent_node().set_live(live))
    })
}

/// Clamp a percentage to the range supported by the indicator.
pub fn percent(value: f32) -> f32 {
    if value.is_nan() { 0. } else { value.clamp(0., 100.) }
}

/// Report the task's actual progress before any visual interpolation.
/// An indeterminate task has no current numeric value.
pub fn progress(
    id: impl Into<ElementId>,
    name: Option<SharedString>,
    value: Option<f32>,
    window: &Window,
) -> Stateful<Div> {
    div().id(id).when(window.is_a11y_active(), |d| {
        d.role(Role::ProgressIndicator)
            .when_some(name, |d, name| d.aria_label(name))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .when_some(value, |d, value| d.aria_numeric_value(f64::from(percent(value))))
    })
}
