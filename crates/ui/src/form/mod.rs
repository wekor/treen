//! Form layout, validation and submission helpers.

use treen_theme::StatusColor;
mod grid;

pub use grid::{Form, v_form};

use gpui::*;

use crate::{ActiveTheme, Badge, Button, ButtonVariants, DialogFooter, Field, GroupBox, Input, InputState, tr};

/// A labelled field that keeps its natural height in a dialog column.
pub fn form_field(label: impl Into<SharedString>, input: impl IntoElement) -> Field {
    Field::new().flex_none().min_w_0().label(label.into()).child(input)
}

/// Set or clear the validation message below a field.
pub fn with_error(field: Field, error: Option<SharedString>) -> Field {
    field.error(error)
}

/// Redraw the owner on input changes so it can update validation messages.
/// Subscribe once when creating the input.
pub fn redraw_on_change<V: 'static>(input: &Entity<InputState>, cx: &mut Context<V>) {
    cx.subscribe(input, |_, _, e: &crate::InputEvent, cx| {
        if matches!(e, crate::InputEvent::Change) {
            cx.notify();
        }
    })
    .detach();
}

/// Request a form redraw after the user confirms a single choice or toggles a choice in a multiple selection.
pub fn redraw_on_select<V: 'static, T: crate::SelectableItem>(
    select: &Entity<crate::SelectState<T>>,
    cx: &mut Context<V>,
) {
    cx.subscribe(select, |_, _, _: &crate::SelectEvent<T::Value>, cx| cx.notify())
        .detach();
}

/// Validation messages keyed by field. Use [`form_error`] for errors that apply to the whole form.
#[derive(Clone)]
pub struct FieldErrors<K>(Vec<(K, SharedString)>);

impl<K> Default for FieldErrors<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: PartialEq> FieldErrors<K> {
    /// Set the message for a field, replacing any previous message.
    pub fn set(&mut self, field: K, why: impl Into<SharedString>) {
        self.0.retain(|(k, _)| *k != field);
        self.0.push((field, why.into()));
    }

    /// The current validation message for a field, if any.
    pub fn of(&self, field: K) -> Option<SharedString> {
        self.0.iter().find(|(k, _)| *k == field).map(|(_, why)| why.clone())
    }

    /// Whether the field should be marked invalid.
    pub fn has(&self, field: K) -> bool {
        self.0.iter().any(|(k, _)| *k == field)
    }
}

impl<K> FieldErrors<K> {
    /// Whether the form has no field errors.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Remove all field errors.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// A medium text input for a form.
pub fn form_input(state: &Entity<InputState>) -> Input {
    Input::new(state)
}

/// A focusable field whose value can be selected and copied without allowing edits.
pub fn read_only(state: &Entity<InputState>) -> Input {
    Input::new(state).read_only(true)
}

/// Create the input state for a [`read_only`] field with the given value.
pub fn read_only_state<V: 'static>(
    value: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Entity<InputState> {
    let value = value.into();
    cx.new(|cx| InputState::new(window, cx).default_value(value))
}

/// Display an optional validation message for the whole form.
#[must_use]
pub fn form_error(error: Option<SharedString>, cx: &App) -> impl IntoElement {
    div().children(error.map(|e| {
        div()
            .text_size(cx.theme().font().body_size())
            .text_color(cx.theme().status(StatusColor::Destructive).text)
            .child(e)
    }))
}

/// One pending submission for a dialog or sheet. Its layer ID is unique across windows.
#[derive(Clone, Default)]
pub struct Saving(std::rc::Rc<std::cell::Cell<Option<usize>>>);

impl Saving {
    /// Clones belong to the same form. A deferred close can run after its owner has opened another one.
    pub fn same_form(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }

    /// Whether a submission is pending for this form.
    pub fn busy(&self) -> bool {
        self.0.get().is_some()
    }

    /// Start a submission if a dialog is active and this form is idle.
    pub fn start(&self, window: &mut Window, cx: &App) -> bool {
        self.begin(super::overlay::active_dialog(window, cx), window)
    }

    /// Start a submission if a sheet is active and this form is idle.
    pub fn start_sheet(&self, window: &mut Window, cx: &App) -> bool {
        self.begin(super::overlay::active_sheet(window, cx), window)
    }

    fn begin(&self, id: Option<usize>, window: &mut Window) -> bool {
        if self.busy() {
            return false;
        }
        let Some(id) = id else { return false };
        self.0.set(Some(id));
        window.refresh();
        true
    }

    /// Finish the submission and optionally close its original layer.
    /// Only display errors when this returns `true`, meaning the submitting layer was still active.
    pub fn end(&self, close: bool, window: &mut Window, cx: &mut App) -> bool {
        let Some(id) = self.0.take() else { return false };
        let current = super::overlay::active_sheet(window, cx) == Some(id)
            || super::overlay::active_dialog(window, cx) == Some(id);
        if close {
            super::overlay::close(id, window, cx);
        } else {
            window.refresh();
        }
        current
    }
}

/// A dialog footer with Cancel and Submit buttons. Pending submissions disable Submit.
pub fn form_buttons(
    id: &'static str,
    ok: impl Into<SharedString>,
    pending: bool,
    on_ok: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> DialogFooter {
    DialogFooter::new()
        .child(
            Button::new((id, 0usize))
                .outline()
                .label(tr("common.cancel"))
                .on_click(|_, window, cx| crate::cancel_dialog(window, cx)),
        )
        .child(
            Button::new((id, 1usize))
                .primary()
                .label(ok)
                .loading(pending)
                .on_click(on_ok),
        )
}

/// Show a note beside the field label. The supplied control determines whether the value is editable.
pub fn fixed_field(label: &'static str, note: &'static str, input: impl IntoElement) -> Field {
    Field::new()
        .flex_none()
        .min_w_0()
        .accessibility_label(label)
        .label_fn(move |_, cx| {
            div()
                .flex()
                .items_center()
                .gap(cx.theme().space().s4)
                .child(label)
                .child(Badge::secondary().label(note))
        })
        .child(input)
}

/// Stack field groups vertically using the theme's spacing.
pub fn form_groups(groups: impl IntoIterator<Item = GroupBox>, cx: &App) -> Div {
    div().flex().flex_col().gap(cx.theme().space().s20).children(groups)
}

#[cfg(test)]
mod tests {
    use super::{FieldErrors, v_form};
    use crate::{field, tests::themed_app};
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, canvas, px};

    #[test]
    fn field_errors_replace_only_the_matching_message_and_can_be_cleared_for_retry() {
        let mut errors = FieldErrors::default();
        errors.set(String::from("name"), "Required");
        errors.set(String::from("email"), "Invalid address");
        errors.set(String::from("name"), "Already taken");

        assert_eq!(errors.of(String::from("name")).as_deref(), Some("Already taken"));
        assert_eq!(errors.of(String::from("email")).as_deref(), Some("Invalid address"));
        assert!(!errors.has(String::from("phone")));
        errors.clear();
        assert!(errors.is_empty());
        assert_eq!(errors.of(String::from("name")), None);
    }

    struct Fields {
        columns: u16,
        override_columns: Option<u16>,
    }

    impl Render for Fields {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cell = |span, width| {
                field().label("Name").col_span(span).child(
                    canvas(
                        move |bounds, _, _| assert_eq!(bounds.size.width, px(width)),
                        |_, (), _, _| {},
                    )
                    .w_full()
                    .h_1(),
                )
            };
            let mut form = v_form().columns(self.columns);
            if let Some(columns) = self.override_columns {
                form = form.grid_cols(columns);
            }
            let single = match self.override_columns.unwrap_or(self.columns) {
                2 => 100.,
                _ => 200.,
            };
            form.w(px(200.))
                .gap_0()
                .child(cell(3, 200.))
                .children([cell(0, single), cell(1, single)])
        }
    }

    #[test]
    fn spans_stay_within_the_grid_and_equal_labels_keep_distinct_groups() {
        let mut app = themed_app();
        for (columns, override_columns) in [(2, None), (0, None), (2, Some(1)), (1, Some(2))] {
            let (_, cx) = app.add_window_view(|_, _| Fields {
                columns,
                override_columns,
            });
            cx.simulate_accessibility_activation();
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = crate::tests::accessibility_nodes(w);
                let groups = nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "Group" && n["aria"]["label"] == "Name");
                assert_eq!(groups.count(), 3);
            });
        }
    }
}
