//! One question at a time. Only enabled questions participate in progress and submission.

mod controls;
#[cfg(test)]
mod tests;

use gpui::*;
use hashbrown::HashSet;
use std::fmt;

use crate::input::{InputEvent, InputState};
pub(crate) use controls::bind_keys;
pub use controls::{ChoiceRow, OnSubmit, QuestionnaireControls, QuestionnaireShortcuts};

/// A fixed answer. Its value identifies it independently of its visible label.
#[derive(Clone)]
#[must_use]
pub struct QuestionnaireChoice {
    /// Unique value within the question.
    pub value: SharedString,
    /// Text shown beside the indicator.
    pub label: SharedString,
    /// Supporting detail inside the same hit target.
    pub description: Option<SharedString>,
    /// Unavailable options remain visible but cannot be selected.
    pub disabled: bool,
    default_checked: bool,
    checked: bool,
}

impl QuestionnaireChoice {
    /// Create an enabled, unchecked answer.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
            default_checked: false,
            checked: false,
        }
    }

    /// Explain the choice below the label.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Omit this choice from keyboard navigation and shortcut assignment.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Select this answer initially and after reset.
    pub fn default_checked(mut self, checked: bool) -> Self {
        self.default_checked = checked;
        self
    }
}

impl<V: Into<SharedString>, L: Into<SharedString>> From<(V, L)> for QuestionnaireChoice {
    fn from((value, label): (V, L)) -> Self {
        Self::new(value, label)
    }
}

/// One answer in a draft or a successful submission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireAnswer {
    /// Stable question name.
    pub name: SharedString,
    /// Selected values in display order.
    pub choices: Vec<SharedString>,
    /// Committed text, excluding empty and whitespace-only input.
    pub text: Option<SharedString>,
    /// The user explicitly skipped this optional question.
    pub skipped: bool,
}

type Validator = Box<dyn Fn(&QuestionnaireAnswer) -> Result<(), SharedString>>;

/// One question. With no fixed choices, the question accepts a text answer.
#[must_use]
pub struct QuestionnaireItem {
    /// Stable identifier, unique in this questionnaire.
    pub name: SharedString,
    /// The question, also used as the accessible group name.
    pub title: SharedString,
    /// Optional instructions.
    pub description: Option<SharedString>,
    /// Whether skipping is prohibited.
    pub required: bool,
    /// Whether several choices and freeform text can be submitted together.
    pub multiple: bool,
    /// The available choices, in display order.
    pub choices: Vec<QuestionnaireChoice>,
    disabled: bool,
    input: Option<(SharedString, SharedString)>,
    default_value: SharedString,
    validate: Option<Validator>,
}

impl QuestionnaireItem {
    /// Create an optional question. Fixed choices are mutually exclusive by default.
    pub fn new(name: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            title: title.into(),
            description: None,
            required: false,
            multiple: false,
            choices: Vec::new(),
            disabled: false,
            input: None,
            default_value: SharedString::default(),
            validate: None,
        }
    }

    /// Provide supporting instructions.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Require an answer before continuing.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Use checkboxes and allow text alongside selected choices.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Exclude the question until enabled by the host.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Append fixed answers as value/label pairs or [`QuestionnaireChoice`]s.
    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<QuestionnaireChoice>>) -> Self {
        self.choices.extend(choices.into_iter().map(Into::into));
        self
    }

    /// Add a text answer with an accessible name and an independent placeholder.
    pub fn input(mut self, label: impl Into<SharedString>, placeholder: impl Into<SharedString>) -> Self {
        self.input = Some((label.into(), placeholder.into()));
        self
    }

    /// Initial contents of the text input. Nonblank text takes precedence over a radio default.
    pub fn default_value(mut self, text: impl Into<SharedString>) -> Self {
        self.default_value = crate::input::normalize_value(text.into(), false);
        self
    }

    /// Check a nonempty answer before advancing. Return a localized message on failure.
    pub fn validate(mut self, check: impl Fn(&QuestionnaireAnswer) -> Result<(), SharedString> + 'static) -> Self {
        self.validate = Some(Box::new(check));
        self
    }
}

/// Validation feedback for the current item. The view translates the built-in reasons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionnaireError {
    /// A required answer is missing.
    Required,
    /// An optional question still needs an answer or an explicit skip.
    Unanswered,
    /// The host rejected the answer.
    Message(SharedString),
}

/// Invalid question definitions, reported before creating any controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionnaireSchemaError {
    /// Two questions share a name, including questions initially disabled.
    DuplicateItem(SharedString),
    /// Two choices in the same question share a value.
    DuplicateChoice {
        /// Question name.
        item: SharedString,
        /// Repeated choice value.
        choice: SharedString,
    },
    /// A required question has neither an enabled choice nor a text alternative.
    NoEnabledAnswer(SharedString),
}

impl fmt::Display for QuestionnaireSchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateItem(name) => write!(f, "duplicate question name {name:?}"),
            Self::DuplicateChoice { item, choice } => write!(f, "duplicate choice {choice:?} in question {item:?}"),
            Self::NoEnabledAnswer(name) => write!(f, "required question {name:?} has no available answer"),
        }
    }
}

impl std::error::Error for QuestionnaireSchemaError {}

fn duplicate<T>(items: &[T], key: impl Fn(&T) -> &SharedString) -> Option<&SharedString> {
    // Keep common short lists allocation-free and bound the work on large lists.
    if items.len() <= 8 {
        for (i, item) in items.iter().enumerate() {
            let value = key(item);
            if items[..i].iter().any(|previous| key(previous) == value) {
                return Some(value);
            }
        }
        return None;
    }
    let mut seen = HashSet::with_capacity(items.len());
    items.iter().map(key).find(|value| !seen.insert(*value))
}

struct Page {
    item: QuestionnaireItem,
    choice_focus: Vec<FocusHandle>,
    input: Option<Entity<InputState>>,
    skipped: bool,
    error: Option<QuestionnaireError>,
}

impl Page {
    fn new(item: QuestionnaireItem) -> Self {
        let mut page = Self {
            item,
            choice_focus: Vec::new(),
            input: None,
            skipped: false,
            error: None,
        };
        page.restore_choices();
        page
    }

    fn accepts_text(&self) -> bool {
        self.item.input.is_some() || self.item.choices.is_empty()
    }

    fn prepared(&self) -> bool {
        self.input.is_some() || !self.choice_focus.is_empty()
    }

    // Keep editors and their window listeners out of unvisited questions. Retain
    // them once mounted so going back preserves selection and undo history.
    fn prepare(&mut self, index: usize, window: &mut Window, cx: &mut Context<QuestionnaireState>) {
        if self.prepared() {
            return;
        }
        self.choice_focus = self.item.choices.iter().map(|_| cx.focus_handle()).collect();
        if self.accepts_text() {
            let input = cx.new(|cx| {
                let mut field = InputState::new(window, cx).default_value(self.item.default_value.clone());
                if let Some((_, placeholder)) = &self.item.input {
                    field = field.placeholder(placeholder.clone());
                }
                field
            });
            cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
                if *event == InputEvent::Change {
                    let page = &mut this.pages[index];
                    if !page.item.multiple && page.text(cx).is_some() {
                        for choice in &mut page.item.choices {
                            choice.checked = false;
                        }
                    }
                    page.changed(cx);
                    cx.notify();
                }
            })
            .detach();
            self.input = Some(input);
        }
    }

    fn focused_choice(&self, window: &Window) -> Option<usize> {
        self.choice_focus.iter().position(|focus| focus.is_focused(window))
    }

    fn restore_choices(&mut self) {
        let mut taken = self.accepts_text() && !self.item.default_value.trim().is_empty();
        for choice in &mut self.item.choices {
            choice.checked = !choice.disabled && choice.default_checked && (self.item.multiple || !taken);
            taken |= choice.checked;
        }
    }

    fn text(&self, cx: &App) -> Option<SharedString> {
        let value = match &self.input {
            Some(input) => input.read(cx).value(),
            None if self.accepts_text() => self.item.default_value.clone(),
            None => return None,
        };
        (!value.trim().is_empty()).then_some(value)
    }

    fn answered(&self, cx: &App) -> bool {
        self.item.choices.iter().any(|choice| choice.checked) || self.text(cx).is_some()
    }

    fn answer(&self, cx: &App) -> QuestionnaireAnswer {
        let mut selected = self
            .item
            .choices
            .iter()
            .filter(|choice| choice.checked)
            .map(|choice| choice.value.clone());
        let choices = if self.item.multiple {
            selected.collect()
        } else {
            selected.next().into_iter().collect()
        };
        QuestionnaireAnswer {
            name: self.item.name.clone(),
            choices,
            text: self.text(cx),
            skipped: self.skipped,
        }
    }

    // A successful submission can reuse the exact answer seen by the validator.
    fn validate(&mut self, cx: &App, submission: Option<&mut Vec<QuestionnaireAnswer>>) -> bool {
        self.error = None;
        if !self.skipped && !self.answered(cx) {
            self.error = Some(if self.item.required {
                QuestionnaireError::Required
            } else {
                QuestionnaireError::Unanswered
            });
            return false;
        }
        let validator = self.item.validate.as_ref().filter(|_| !self.skipped);
        if validator.is_some() || submission.is_some() {
            let answer = self.answer(cx);
            if let Some(check) = validator
                && let Err(message) = check(&answer)
            {
                self.error = Some(QuestionnaireError::Message(message));
                return false;
            }
            if let Some(answers) = submission {
                answers.push(answer);
            }
        }
        true
    }

    fn changed(&mut self, cx: &App) {
        self.skipped = false;
        if self.error.is_some() {
            self.validate(cx, None);
        }
    }

    fn set_text(&self, text: SharedString, window: &mut Window, cx: &mut App) {
        if let Some(input) = &self.input {
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }
}

/// Persistent questions, drafts and navigation for one questionnaire in one window.
/// Observe this entity to react to edits or change which questions are enabled.
pub struct QuestionnaireState {
    pages: Vec<Page>,
    enabled: Vec<usize>,
    position: usize,
    focus: FocusHandle,
}

impl Focusable for QuestionnaireState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl QuestionnaireState {
    /// Check the definitions and select the first enabled question. Editors and
    /// choice controls are created when the corresponding question is first shown.
    ///
    /// # Errors
    /// Returns [`QuestionnaireSchemaError`] for duplicate names, repeated choice
    /// values within a question, or a required question with no available answer.
    pub fn new(items: impl IntoIterator<Item = QuestionnaireItem>, cx: &App) -> Result<Self, QuestionnaireSchemaError> {
        let pages: Vec<_> = items.into_iter().map(Page::new).collect();
        if let Some(name) = duplicate(&pages, |p| &p.item.name) {
            return Err(QuestionnaireSchemaError::DuplicateItem(name.clone()));
        }
        for page in &pages {
            let item = &page.item;
            if let Some(choice) = duplicate(&item.choices, |c| &c.value) {
                return Err(QuestionnaireSchemaError::DuplicateChoice {
                    item: item.name.clone(),
                    choice: choice.clone(),
                });
            }
            if item.required && !page.accepts_text() && item.choices.iter().all(|c| c.disabled) {
                return Err(QuestionnaireSchemaError::NoEnabledAnswer(item.name.clone()));
            }
        }
        let enabled = pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (!p.item.disabled).then_some(i))
            .collect();
        Ok(Self {
            pages,
            enabled,
            position: 0,
            focus: cx.focus_handle().tab_stop(false),
        })
    }

    fn index(&self) -> Option<usize> {
        self.enabled.get(self.position).copied()
    }

    fn page(&self) -> Option<&Page> {
        self.index().map(|i| &self.pages[i])
    }

    fn owns_focus(&self, window: &Window, cx: &App) -> bool {
        // A second change in the same update can precede the first draw of the new answer.
        self.focus.contains_focused(window, cx)
            || self.page().is_some_and(|page| {
                page.input
                    .as_ref()
                    .is_some_and(|input| input.focus_handle(cx).is_focused(window))
                    || page.focused_choice(window).is_some()
            })
    }

    // Make the only available input ready for typing. Otherwise keep shortcuts active.
    fn focus_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index() else {
            window.blur(cx);
            return;
        };
        let page = &mut self.pages[index];
        if page.accepts_text() && page.item.choices.iter().all(|choice| choice.disabled) {
            page.prepare(index, window, cx);
            if let Some(input) = &page.input {
                input.focus_handle(cx).focus(window, cx);
                return;
            }
        }
        self.focus.focus(window, cx);
    }

    fn focus_invalid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.enabled[self.position];
        let page = &mut self.pages[index];
        page.prepare(index, window, cx);
        let input = page.input.as_ref().map(|i| i.focus_handle(cx));
        if let Some(field) = &input
            && (field.is_focused(window) || page.text(cx).is_some())
        {
            field.focus(window, cx);
            return;
        }
        let choices = &page.item.choices;
        let choice = choices
            .iter()
            .position(|c| c.checked)
            .or_else(|| choices.iter().position(|c| !c.disabled));
        if let Some(i) = choice {
            page.choice_focus[i].focus(window, cx);
        } else {
            input.as_ref().unwrap_or(&self.focus).focus(window, cx);
        }
    }

    /// The active question, or none when the collection is empty or entirely disabled.
    pub fn current(&self) -> Option<&QuestionnaireItem> {
        self.page().map(|p| &p.item)
    }

    /// One-based position and total among enabled items, or (0, 0) for an empty flow.
    pub fn progress(&self) -> (usize, usize) {
        ((self.position + 1).min(self.enabled.len()), self.enabled.len())
    }

    /// Validation feedback for the visible question.
    pub fn error(&self) -> Option<&QuestionnaireError> {
        self.page()?.error.as_ref()
    }

    /// Read a draft by question name, including a temporarily disabled question.
    pub fn answer(&self, name: &str, cx: &App) -> Option<QuestionnaireAnswer> {
        self.pages.iter().find(|p| p.item.name == name).map(|p| p.answer(cx))
    }

    /// Read all enabled answers in question order, including explicit skips.
    pub fn answers(&self, cx: &App) -> Vec<QuestionnaireAnswer> {
        self.enabled.iter().map(|&i| self.pages[i].answer(cx)).collect()
    }

    /// Exclude a conditional question without discarding its draft. If it is active,
    /// move to the following question or, at the end, the previous one. Focus
    /// follows the change only if it was inside this questionnaire.
    pub fn set_disabled(&mut self, name: &str, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.pages.iter().position(|p| p.item.name == name) else {
            return;
        };
        let page = &mut self.pages[index];
        if page.item.disabled == disabled {
            return;
        }
        page.item.disabled = disabled;
        let current = self.index().unwrap_or(index);
        let refocus = disabled && current == index && self.owns_focus(window, cx);
        let slot = self.enabled.partition_point(|&i| i < index);
        if disabled {
            self.enabled.remove(slot);
        } else {
            self.enabled.insert(slot, index);
        }
        self.position = self
            .enabled
            .partition_point(|&i| i < current)
            .min(self.enabled.len().saturating_sub(1));
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Show a named enabled item without validation, for example when resuming a draft.
    /// Focus follows the change only if it was inside this questionnaire.
    pub fn set_current(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(position) = self.enabled.iter().position(|&i| self.pages[i].item.name == name)
            && position != self.position
        {
            let refocus = self.owns_focus(window, cx);
            self.position = position;
            if refocus {
                self.focus_current(window, cx);
            }
            cx.notify();
        }
    }

    /// Restore initial answers, clear errors and return to the first enabled question.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for page in &mut self.pages {
            page.restore_choices();
            page.set_text(page.item.default_value.clone(), window, cx);
            page.error = None;
            page.skipped = false;
        }
        let refocus = self.owns_focus(window, cx);
        self.position = 0;
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }
}
