//! A sequence of questions with fixed answers, text input and explicit skipping.

#[cfg(test)]
mod tests;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::rc::Rc;
use treen_base::questionnaire::{ChoiceRow, OnSubmit, QuestionnaireControls};
pub use treen_base::questionnaire::{
    QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireError, QuestionnaireItem, QuestionnaireSchemaError,
    QuestionnaireShortcuts, QuestionnaireState,
};
use treen_theme::StatusColor;

use crate::style::{LABEL_MARK_SIZE, LabelMetrics};
use crate::{ActiveTheme as _, Button, IconName, Input, radio_mark, tr};

/// Present one question at a time. Keep the state in the host and render it with
/// `Questionnaire::new(&state)`. The host decides what to display after submission.
///
/// An optional question needs an answer or an explicit Skip. Previous preserves
/// drafts. Moving to a text-only question focuses its input. On the last item,
/// Submit returns to the first invalid answer. Check the definitions with
/// [`QuestionnaireState::new`] before creating the GPUI entity.
///
/// ```no_run
/// # use treen_ui as treen;
/// use gpui::{App, AppContext, Entity, IntoElement};
/// use treen::{Questionnaire, QuestionnaireItem, QuestionnaireSchemaError, QuestionnaireState};
///
/// fn create(cx: &mut App) -> Result<Entity<QuestionnaireState>, QuestionnaireSchemaError> {
///     let items = [
///         QuestionnaireItem::new("mode", "How do you work?").required(true)
///             .choices([("solo", "On my own"), ("team", "With a team")]),
///         QuestionnaireItem::new("notes", "Anything else?"),
///     ];
///     let state = QuestionnaireState::new(items, cx)?;
///     Ok(cx.new(|_| state))
/// }
///
/// fn survey(state: &Entity<QuestionnaireState>) -> impl IntoElement + use<> {
///     Questionnaire::new(state).on_submit(|answers, _, _| {
///         println!("{answers:?}");
///     })
/// }
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Questionnaire {
    state: Entity<QuestionnaireState>,
    shortcuts: Option<QuestionnaireShortcuts>,
    submit: Option<OnSubmit>,
    submit_label: Option<SharedString>,
    disabled: bool,
    show_progress: bool,
    style: StyleRefinement,
}

impl Questionnaire {
    /// Display an existing questionnaire, using its entity ID to scope interactions.
    pub fn new(state: &Entity<QuestionnaireState>) -> Self {
        Self {
            state: state.clone(),
            shortcuts: None,
            submit: None,
            submit_label: None,
            disabled: false,
            show_progress: true,
            style: StyleRefinement::default(),
        }
    }

    /// Display and accept answer shortcuts while focus is inside the questionnaire.
    /// Text editors keep their normal typing behavior.
    pub fn shortcuts(mut self, shortcuts: QuestionnaireShortcuts) -> Self {
        self.shortcuts = Some(shortcuts);
        self
    }

    /// Hide the default question count when providing progress elsewhere.
    pub fn show_progress(mut self, show: bool) -> Self {
        self.show_progress = show;
        self
    }

    /// Customize the final action, for example "Save plan".
    pub fn submit_label(mut self, label: impl Into<SharedString>) -> Self {
        self.submit_label = Some(label.into());
        self
    }

    /// Block interaction, for example while saving an answer.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Receive the validated answers in question order. The callback can reset the state.
    pub fn on_submit(mut self, submit: impl Fn(&[QuestionnaireAnswer], &mut Window, &mut App) + 'static) -> Self {
        self.submit = Some(Rc::new(submit));
        self
    }
}

impl Styled for Questionnaire {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Questionnaire {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(mut controls) = QuestionnaireControls::new(&self.state, window, cx) else {
            return div().into_any_element();
        };
        controls.shortcuts = self.shortcuts;
        controls.submit = self.submit;
        controls.disabled = self.disabled;
        let state = self.state.read(cx);
        let item = state.current().unwrap();
        let (current, total) = state.progress();
        let error = state.error().map(|error| match error {
            QuestionnaireError::Required => tr("questionnaire.required").into(),
            QuestionnaireError::Unanswered => tr("questionnaire.unanswered").into(),
            QuestionnaireError::Message(message) => message.clone(),
        });
        let description = match (&item.description, &error) {
            (Some(help), Some(message)) => Some(format!("{help}\n{message}").into()),
            _ => item.description.clone().or_else(|| error.clone()),
        };
        let t = cx.theme();
        let space = t.space();
        let metrics = LabelMetrics::new(window, t);
        let mut root = controls
            .root(description.clone(), cx)
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(space.s16)
            .text_color(t.foreground)
            .map(crate::overrides(&self.style));
        if self.show_progress {
            let text: SharedString = tr("questionnaire.progress")
                .replace("{current}", &current.to_string())
                .replace("{total}", &total.to_string())
                .into();
            root = root.child(
                controls
                    .progress(text.clone(), cx)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground)
                    .child(text),
            );
        }
        let heading = div()
            .flex()
            .flex_col()
            .gap(space.s4)
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(t.typography().leading_snug))
                    .child(item.title.clone()),
            )
            .when_some(item.description.clone(), |d, text| {
                d.child(div().text_sm().text_color(t.muted_foreground).child(text))
            });
        let mut answers = div().min_w_0().flex().flex_col().gap(space.s8);
        if !item.choices.is_empty() {
            let (group, rows) = controls.choices(window, cx);
            answers = answers.child(
                group
                    .flex()
                    .flex_col()
                    .gap(space.s8)
                    .children(rows.map(|row| choice(row, item.multiple, error.is_some(), metrics, window, cx))),
            );
        }
        if let Some((state, label)) = controls.input(cx) {
            let field = treen_base::field::FieldInfo::new(
                None,
                description,
                treen_base::ControlState {
                    required: item.required,
                    invalid: error.is_some(),
                    ..Default::default()
                },
            );
            let input = Input::new(state)
                .accessibility_label(label.clone())
                .disabled(self.disabled);
            answers = answers.child(field.group(0, div().child(input)));
        }
        if let Some(message) = error {
            answers = answers.child(
                treen_base::feedback::message("error", None, &message, accesskit::Live::Assertive, window)
                    .text_sm()
                    .text_color(t.status(StatusColor::Destructive).text)
                    .child(message),
            );
        }
        let last = current == total;
        let primary = if last {
            self.submit_label.unwrap_or_else(|| tr("questionnaire.submit").into())
        } else {
            tr("questionnaire.next").into()
        };
        let actions = div()
            .id(("actions", current))
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space.s8)
            .when(current > 1, |row| {
                let back = controls.clone();
                row.child(
                    Button::new("previous")
                        .outline()
                        .label(tr("questionnaire.previous"))
                        .disabled(self.disabled)
                        .on_click(move |_, window, cx| back.previous(window, cx)),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(space.s8)
                    .when(!item.required, |row| {
                        let skip = controls.clone();
                        row.child(
                            Button::new("skip")
                                .outline()
                                .label(tr("questionnaire.skip"))
                                .disabled(self.disabled)
                                .on_click(move |_, window, cx| skip.skip(window, cx)),
                        )
                    })
                    .child(
                        Button::new(if last { "submit" } else { "next" })
                            .label(primary)
                            .disabled(self.disabled)
                            .aria_keyshortcuts(if cx.platform_info().is_mac() {
                                "Meta+Enter"
                            } else {
                                "Control+Enter"
                            })
                            .on_click(move |_, window, cx| controls.confirm(window, cx)),
                    ),
            );
        root.child(heading).child(answers).child(actions).into_any_element()
    }
}

fn choice(
    row: ChoiceRow<'_>,
    multiple: bool,
    invalid: bool,
    metrics: LabelMetrics,
    window: &mut Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let ChoiceRow {
        control,
        choice,
        checked,
        shortcut,
    } = row;
    let t = cx.theme();
    let space = t.space();
    let disabled = control.is_disabled();
    let border = if invalid {
        t.destructive
    } else if checked {
        t.primary.opacity(0.4)
    } else {
        t.input
    };
    let label = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(space.s2)
        .child(choice.label.clone())
        .when_some(choice.description.clone(), |d, text| {
            d.child(div().text_color(t.muted_foreground).child(text))
        });
    let mark = if multiple {
        let style = crate::field::choice::mark_style(checked, false, Default::default(), cx);
        crate::checkbox::check_mark(metrics, style, IconName::Check, f32::from(checked), cx).into_any_element()
    } else {
        radio_mark(checked, false, cx)
            .my(metrics.mark_margin(LABEL_MARK_SIZE))
            .into_any_element()
    };
    control
        .flex()
        .flex_none()
        .items_start()
        .min_w_0()
        .gap(space.s10)
        .px(space.s12)
        .py(space.s10)
        .min_h(rems(2.75))
        .rounded(t.radius().r8)
        .border_1()
        .border_color(border)
        .text_size(metrics.text_size)
        .line_height(metrics.height)
        .when(checked, |d| d.bg(t.muted))
        .when(!checked && t.is_dark(), |d| d.bg(t.input.opacity(0.2)))
        .when(disabled, |d| {
            d.opacity(t.tokens().disabled_opacity).cursor_not_allowed()
        })
        .when(!disabled, |d| {
            d.cursor_pointer()
                .when(!checked, |d| d.hover(|s| s.bg(t.muted.opacity(0.5))))
                .when(window.last_input_was_keyboard(), |d| {
                    d.focus_visible(|s| s.shadow(crate::halo(cx)))
                })
        })
        .child(mark)
        .child(label)
        .when_some(shortcut, |d, key| {
            d.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(space.s20)
                    .rounded(t.radius().r6)
                    .border_1()
                    .border_color(t.input)
                    .bg(t.background)
                    .text_color(t.muted_foreground)
                    .text_size(rems(0.625))
                    .font_weight(FontWeight::MEDIUM)
                    .child(Text::new_inaccessible(key)),
            )
        })
}
