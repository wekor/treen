//! Activation, accessible answer groups and keyboard routing shared by questionnaire views.

use super::*;
use crate::{
    ControlState, LayoutDirection, Pressable, RadioOption, Step, checkbox, input::Navigation, interaction::ArrowKeys,
};
use gpui::prelude::FluentBuilder as _;
use std::rc::Rc;

const CONTEXT: &str = "TreenQuestionnaire";

pub(crate) fn bind_keys(cx: &mut App) {
    // An editor action loses KeyDownEvent::is_held. Route only the two confirmation
    // keys to the questionnaire's raw key handler, leaving other editors alone.
    let input = format!("{CONTEXT} > {}", crate::input::CONTEXT);
    let secondary = if cx.platform_info().is_mac() {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([
        KeyBinding::new("enter", NoAction, Some(&input)),
        KeyBinding::new(secondary, NoAction, Some(&input)),
    ]);
}

/// Single-key shortcuts, assigned in display order to enabled choices only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionnaireShortcuts {
    /// A through Z.
    Letters,
    /// 1 through 9.
    Numbers,
}

impl QuestionnaireShortcuts {
    fn key(self, position: usize) -> Option<char> {
        match self {
            Self::Letters if position < 26 => Some(char::from(b'A' + position as u8)),
            Self::Numbers if position < 9 => Some(char::from(b'1' + position as u8)),
            _ => None,
        }
    }

    fn choice_for_shortcut(self, choices: &[QuestionnaireChoice], key: &str) -> Option<usize> {
        let key = key.chars().next()?.to_ascii_uppercase();
        let enabled = choices.iter().enumerate().filter(|(_, choice)| !choice.disabled);
        for (position, (index, _)) in enabled.enumerate() {
            if self.key(position)? == key {
                return Some(index);
            }
        }
        None
    }
}

/// A fixed answer with its keyboard and pointer behavior already attached.
pub struct ChoiceRow<'a> {
    /// Style this single hit target and add the indicator, label and shortcut.
    pub control: Pressable,
    /// Visible content and identity.
    pub choice: &'a QuestionnaireChoice,
    /// Selection state.
    pub checked: bool,
    /// Optional key to display.
    pub shortcut: Option<SharedString>,
}

/// Receives validated answers after releasing the state borrow.
pub type OnSubmit = Rc<dyn Fn(&[QuestionnaireAnswer], &mut Window, &mut App)>;

/// Bind a frame's controls to the question they were drawn for.
#[derive(Clone)]
pub struct QuestionnaireControls {
    state: Entity<QuestionnaireState>,
    index: usize,
    /// Optional shortcut assignment.
    pub shortcuts: Option<QuestionnaireShortcuts>,
    /// Submission handler shared by the keyboard and navigation actions.
    pub submit: Option<OnSubmit>,
    /// Temporarily block user actions.
    pub disabled: bool,
}

impl QuestionnaireControls {
    /// Build the current question's controls. An empty flow has no interactive surface.
    pub fn new(state: &Entity<QuestionnaireState>, window: &mut Window, cx: &mut App) -> Option<Self> {
        let index = state.read(cx).index()?;
        if !state.read(cx).pages[index].prepared() {
            state.update(cx, |state, cx| state.pages[index].prepare(index, window, cx));
        }
        Some(Self {
            state: state.clone(),
            index,
            shortcuts: None,
            submit: None,
            disabled: false,
        })
    }

    fn active(&self, cx: &App) -> bool {
        !self.disabled && self.state.read(cx).index() == Some(self.index)
    }

    /// Render the current question as one focus scope. Pass its localized help and error text.
    pub fn root(&self, description: Option<SharedString>, cx: &App) -> Stateful<Div> {
        let state = self.state.read(cx);
        let page = &state.pages[self.index];
        let status = self.status(page);
        let root = div()
            .id(("questionnaire", self.state.entity_id()))
            .role(Role::Group)
            .aria_label(page.item.title.clone())
            .when_some(description, |root, text| root.aria_description(text))
            .a11y_synthetic_children(move |tree| status.apply(tree.parent_node()))
            .tab_group()
            .track_focus(&state.focus);
        if self.disabled {
            return root;
        }
        let keys = self.clone();
        let root = root.capture_key_down(move |event, window, cx| {
            if keys.handle_key(event, window, cx) {
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        if page.input.is_none() {
            return root;
        }
        let mut context = KeyContext::default();
        context.add(CONTEXT);
        let root = root.key_context(context);
        if page.item.choices.is_empty() {
            return root;
        }
        // Only an empty editor can hand vertical navigation back to the choices.
        let input_keys = self.clone();
        root.capture_action(move |action: &Navigation, window, cx| {
            let step = match action {
                Navigation::Up => Step::Previous,
                Navigation::Down => Step::Next,
                _ => return,
            };
            if !input_keys.active(cx) {
                return;
            }
            let page = &input_keys.state.read(cx).pages[input_keys.index];
            let input = page.input.as_ref().unwrap().read(cx);
            if input.is_composing() || !input.value().is_empty() || !input.focus_handle(cx).is_focused(window) {
                return;
            }
            input_keys.move_answer(step, Some(page.item.choices.len()), true, window, cx);
            cx.stop_propagation();
        })
    }

    fn status(&self, page: &Page) -> ControlState {
        ControlState {
            disabled: self.disabled,
            required: page.item.required,
            invalid: page.error.is_some(),
            read_only: false,
        }
    }

    /// Expose the position as a count, independent of how progress is drawn.
    pub fn progress(&self, label: SharedString, cx: &App) -> Stateful<Div> {
        let (current, total) = self.state.read(cx).progress();
        div()
            .id("progress")
            .role(Role::ProgressIndicator)
            .aria_label(label.clone())
            .aria_value(label)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(total as f64)
            .aria_numeric_value(current as f64)
    }

    /// The text editor and its accessible name, if this question accepts text.
    pub fn input<'a>(&self, cx: &'a App) -> Option<(&'a Entity<InputState>, &'a SharedString)> {
        let page = &self.state.read(cx).pages[self.index];
        let name = page.item.input.as_ref().map_or(&page.item.title, |(label, _)| label);
        Some((page.input.as_ref()?, name))
    }

    /// Supply the fixed answers as a named radio group or as independent checkboxes.
    pub fn choices<'a>(
        &self,
        window: &Window,
        cx: &'a App,
    ) -> (Stateful<Div>, impl Iterator<Item = ChoiceRow<'a>> + use<'a>) {
        let page = &self.state.read(cx).pages[self.index];
        let multiple = page.item.multiple;
        let group = div()
            .id(("choices", self.index))
            .role(if multiple { Role::Group } else { Role::RadioGroup })
            .aria_label(page.item.title.clone());
        let stop = if multiple {
            None
        } else {
            page.focused_choice(window)
                .or_else(|| page.item.choices.iter().position(|c| c.checked))
                .or_else(|| page.item.choices.iter().position(|c| !c.disabled))
        };
        let mut enabled_position = 0;
        let controls = self.clone();
        let accessible = window.is_a11y_active();
        let status = self.status(page);
        let rows = page
            .item
            .choices
            .iter()
            .zip(&page.choice_focus)
            .enumerate()
            .map(move |(index, (choice, focus))| {
                let disabled = choice.disabled || controls.disabled;
                let shortcut = if disabled {
                    None
                } else {
                    let key = controls.shortcuts.and_then(|mode| mode.key(enabled_position));
                    enabled_position += 1;
                    key.map(SharedString::from)
                };
                let id = ElementId::from(index);
                let checked = choice.checked;
                let control = if multiple {
                    checkbox(id, checked, false, None).disabled(disabled)
                } else {
                    RadioOption {
                        id,
                        checked,
                        disabled,
                        on_select: None,
                    }
                    .control()
                    .tab_stop(stop == Some(index))
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(page.item.choices.len())
                };
                let control = control
                    .track_focus(focus)
                    .when(!disabled, |c| {
                        let change = controls.clone();
                        c.on_click(move |_, window, cx| change.choose(index, window, cx))
                    })
                    .when(accessible, |c| {
                        c.aria_label(choice.label.clone())
                            .when_some(choice.description.clone(), |c, text| c.aria_description(text))
                            .when_some(shortcut.as_ref(), |c, key| c.aria_keyshortcuts(key))
                            .a11y_synthetic_children(move |tree| {
                                ControlState { disabled, ..status }.apply(tree.parent_node())
                            })
                    });
                ChoiceRow {
                    control,
                    choice,
                    checked,
                    shortcut,
                }
            });
        (group, rows)
    }

    fn choose(&self, index: usize, window: &mut Window, cx: &mut App) {
        if !self.active(cx) {
            return;
        }
        self.state.update(cx, |state, cx| {
            let page = &mut state.pages[self.index];
            if page.item.choices[index].disabled {
                return;
            }
            page.choice_focus[index].focus(window, cx);
            if page.item.multiple {
                page.item.choices[index].checked ^= true;
            } else {
                if page.item.choices[index].checked {
                    return;
                }
                for (i, choice) in page.item.choices.iter_mut().enumerate() {
                    choice.checked = i == index;
                }
                page.set_text(SharedString::default(), window, cx);
            }
            page.changed(cx);
            cx.notify();
        });
    }

    /// Go back without validating or discarding this draft.
    pub fn previous(&self, window: &mut Window, cx: &mut App) {
        if self.active(cx) && self.state.read(cx).position > 0 {
            self.state.update(cx, |state, cx| {
                state.position -= 1;
                state.focus_current(window, cx);
                cx.notify();
            });
        }
    }

    /// Explicitly clear and skip an optional answer, including on the final item.
    pub fn skip(&self, window: &mut Window, cx: &mut App) {
        if !self.active(cx) || self.state.read(cx).pages[self.index].item.required {
            return;
        }
        self.state.update(cx, |state, cx| {
            let page = &mut state.pages[self.index];
            for choice in &mut page.item.choices {
                choice.checked = false;
            }
            page.set_text(SharedString::default(), window, cx);
            page.skipped = true;
            page.error = None;
        });
        self.confirm(window, cx);
    }

    /// Validate before advancing. On the last item, check all enabled questions and submit.
    pub fn confirm(&self, window: &mut Window, cx: &mut App) {
        if !self.active(cx) {
            return;
        }
        let answers = self.state.update(cx, |state, cx| {
            let last = state.position + 1 == state.enabled.len();
            let first = if last { 0 } else { state.position };
            let mut submission = (last && self.submit.is_some()).then(|| Vec::with_capacity(state.enabled.len()));
            cx.notify();
            let mut first_invalid = None;
            for position in first..=state.position {
                if !state.pages[state.enabled[position]].validate(cx, submission.as_mut()) {
                    submission = None;
                    first_invalid.get_or_insert(position);
                }
            }
            if let Some(position) = first_invalid {
                state.position = position;
                state.focus_invalid(window, cx);
                return None;
            }
            if last {
                return submission;
            }
            state.position += 1;
            state.focus_current(window, cx);
            None
        });
        if let (Some(answers), Some(submit)) = (answers, &self.submit) {
            submit(&answers, window, cx);
        }
    }

    fn move_answer(&self, step: Step, from: Option<usize>, include_input: bool, window: &mut Window, cx: &mut App) {
        let page = &self.state.read(cx).pages[self.index];
        let len = page.item.choices.len() + usize::from(include_input && page.input.is_some());
        let Some(index) = step.cycle(len, from, |i| page.item.choices.get(i).is_none_or(|c| !c.disabled)) else {
            return;
        };
        if index == page.item.choices.len() {
            page.input.as_ref().unwrap().focus_handle(cx).focus(window, cx);
        } else if page.item.multiple {
            page.choice_focus[index].clone().focus(window, cx);
        } else {
            self.choose(index, window, cx);
        }
    }

    fn handle_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let key = &event.keystroke;
        if event.prefer_character_input || key.is_ime_in_progress() || window.default_prevented() || !self.active(cx) {
            return false;
        }
        if event.is_held {
            return key.key == "enter";
        }
        let state = self.state.read(cx);
        let page = &state.pages[self.index];
        let secondary = key.modifiers.secondary(cx) && key.modifiers.number_of_modifiers() == 1;
        if let Some(input) = &page.input
            && input.focus_handle(cx).is_focused(window)
        {
            if key.key != "enter" || (key.modifiers.modified() && !secondary) {
                return false;
            }
            if !input.read(cx).is_composing() && (secondary || page.text(cx).is_some()) {
                self.confirm(window, cx);
            }
            return true;
        }
        if key.modifiers.modified() {
            if key.key == "enter" && secondary {
                self.confirm(window, cx);
                return true;
            }
            return false;
        }
        let focused = page.focused_choice(window);
        if let Some(step) = ArrowKeys::Both.step_in(event, window, LayoutDirection::global(cx)) {
            let vertical = matches!(key.key.as_str(), "up" | "down");
            if vertical && (focused.is_some() || state.focus.is_focused(window)) {
                self.move_answer(step, focused, true, window, cx);
            } else if focused.is_some() && !page.item.multiple {
                self.move_answer(step, focused, false, window, cx);
            } else if !vertical && step == Step::Previous && state.position > 0 {
                self.previous(window, cx);
            } else if !vertical
                && step == Step::Next
                && state.position + 1 < state.enabled.len()
                && (page.skipped || page.answered(cx))
            {
                self.confirm(window, cx);
            } else {
                return false;
            }
            return true;
        }
        match key.key.as_str() {
            "enter" if focused.is_some_and(|i| page.item.choices[i].checked) => self.confirm(window, cx),
            key if key.len() == 1 => {
                let Some(index) = self
                    .shortcuts
                    .and_then(|mode| mode.choice_for_shortcut(&page.item.choices, key))
                else {
                    return false;
                };
                self.choose(index, window, cx);
            }
            _ => return false,
        }
        true
    }
}
