//! Plain text fields. A page owns the entity and subscribes to committed edits.
//! The platform talks to the same entity through GPUI's native text input handler.

mod buffer;
mod editor;
mod keys;
mod layout;
mod native;
mod number;
mod selectable;

pub(crate) use buffer::normalize_value;
use buffer::{Buffer, Selection, normalize};
pub use editor::{EditorStyle, editor};
use gpui::*;
pub(super) use keys::{CONTEXT, bind_keys};
pub use keys::{ClipboardAction, Navigation};
use number::Number;
pub use number::Spin;
#[doc(hidden)]
pub use selectable::{LineTarget, SelectableLine};
pub use selectable::{TextSelection, selectable_text, selectable_text_with_highlights};
use std::ops::Range;
use std::time::{Duration, Instant};

/// Single-line field, including password and number fields.
pub type InputState = TextState<false>;
/// Wrapping multiline field.
pub type TextareaState = TextState<true>;

/// Events available to the field owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    /// A user edit was committed. Intermediate IME updates are private to the editor.
    Change,
    /// Enter in a single-line field, or the configured submit shortcut in a text area.
    PressEnter {
        /// Platform command modifier.
        secondary: bool,
        /// Shift modifier.
        shift: bool,
    },
    /// Received keyboard focus.
    Focus,
    /// Lost keyboard focus after committing text and applying number limits.
    Blur,
}

type Validator = Box<dyn Fn(&str, &App) -> bool>;

/// The shared editor state. Use [InputState] or [TextareaState] at the call site.
pub struct TextState<const MULTI: bool> {
    focus: FocusHandle,
    _subscriptions: [Subscription; 2],
    buffer: Buffer,
    validator: Option<Validator>,
    placeholder: SharedString,
    rows: usize,
    // An editable combo box mounts this field's focus handle on the common
    // ancestor of the editor surface and its options.
    in_combo_box: bool,
    submit_on_secondary_enter: bool,
    disabled: bool,
    read_only: bool,
    masked: bool,
    sensitive: bool,
    numeric: bool,
    number: Number,
    layout: Option<layout::Layout>,
    reveal: bool,
    preferred_x: Option<Pixels>,
    dragging: bool,
    caret: bool,
    last_activity: Instant,
}

impl<const MULTI: bool> EventEmitter<InputEvent> for TextState<MULTI> {}

impl<const MULTI: bool> Focusable for TextState<MULTI> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<const MULTI: bool> TextState<MULTI> {
    /// Create a field and connect focus and blur to its owning window.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let subscriptions = [
            cx.on_focus(&focus, window, Self::on_focus),
            cx.on_blur(&focus, window, Self::on_blur),
        ];
        Self {
            focus,
            _subscriptions: subscriptions,
            buffer: Buffer::default(),
            validator: None,
            placeholder: SharedString::default(),
            rows: if MULTI { 2 } else { 1 },
            in_combo_box: false,
            submit_on_secondary_enter: false,
            disabled: false,
            read_only: false,
            masked: false,
            sensitive: false,
            numeric: false,
            number: Number::default(),
            layout: None,
            reveal: true,
            preferred_x: None,
            dragging: false,
            caret: true,
            last_activity: cx.background_executor().now(),
        }
    }

    /// Initial contents, without adding undo history.
    pub fn default_value(mut self, text: impl Into<SharedString>) -> Self {
        self.buffer.reset(text.into(), MULTI);
        self
    }

    /// Hint shown only while empty.
    pub fn placeholder(mut self, hint: impl Into<SharedString>) -> Self {
        self.placeholder = hint.into();
        self
    }

    /// Update the hint without changing the text or selection.
    pub fn set_placeholder(&mut self, hint: impl Into<SharedString>, _: &mut Window, cx: &mut Context<Self>) {
        let hint = hint.into();
        if self.placeholder != hint {
            self.placeholder = hint;
            cx.notify();
        }
    }

    /// Validate an entire proposed edit, including the final result of a conversion.
    pub fn validate(mut self, validator: impl Fn(&str, &App) -> bool + 'static) -> Self {
        self.validator = Some(Box::new(validator));
        self
    }

    /// Last committed text. A composition in progress remains visible only in the editor.
    pub fn value(&self) -> SharedString {
        self.buffer.committed().clone()
    }

    /// Replace the document from the owner, resetting history without a change event.
    pub fn set_value(&mut self, text: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.reset(text.into(), MULTI);
        self.layout = None;
        self.updated(false, window, cx);
    }

    /// Give the enabled field keyboard focus.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled {
            self.focus.focus(window, cx);
        }
    }

    /// Whether the mounted field accepts user edits.
    pub fn is_editable(&self) -> bool {
        !self.disabled && !self.read_only
    }

    /// Whether keys such as Enter and arrows belong to an active input method.
    pub fn is_composing(&self) -> bool {
        self.buffer.marked().is_some()
    }

    /// Whether the current selection may be copied. Cutting also requires edit access.
    pub fn can_copy(&self) -> bool {
        !self.disabled && !self.sensitive && !self.is_composing() && !self.buffer.current.selection.range().is_empty()
    }

    /// Clear as a user edit. The operation participates in validation and undo.
    pub fn clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_all("", window, cx);
    }

    /// Replace all text as a user action, respecting validation and undo.
    pub fn replace_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace(0..self.buffer.current.text.len(), text, window, cx);
    }

    fn on_focus(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.activity(cx);
        cx.emit(InputEvent::Focus);
    }

    fn start_blink(&mut self, cx: &mut Context<Self>) -> Task<()> {
        const PERIOD: Duration = Duration::from_millis(530);
        self.caret = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PERIOD).await;
                if this
                    .update(cx, |s, cx| {
                        let now = cx.background_executor().now();
                        if now.saturating_duration_since(s.last_activity) >= PERIOD {
                            s.caret = !s.caret;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
    }

    fn on_blur(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dragging = false;
        // A conversion can finish on blur. Apply any bound in the same transaction so subscribers
        // never observe an intermediate out-of-range value or a duplicate change.
        let text = &self.buffer.current.text;
        if self.numeric
            && Number::accepts(text)
            && let Some(clamped) = self.number.on_blur(text)
        {
            self.replace_all(&clamped, window, cx);
        } else {
            self.commit_mark(window, cx);
        }
        self.buffer.select(self.buffer.current.selection);
        cx.emit(InputEvent::Blur);
        cx.notify();
    }

    fn activity(&mut self, cx: &mut Context<Self>) {
        self.caret = true;
        self.reveal = true;
        self.preferred_x = None;
        self.last_activity = cx.background_executor().now();
        cx.notify();
    }

    fn updated(&mut self, changed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.activity(cx);
        window.notify_text_input_changed(&self.focus);
        if changed {
            cx.emit(InputEvent::Change);
        }
    }

    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.select(selection);
        self.activity(cx);
        window.notify_text_selection_changed(&self.focus);
    }

    fn replace(&mut self, range: Range<usize>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editable() {
            return;
        }
        let text = normalize(text, MULTI);
        let now = cx.background_executor().now();
        let changed = self.buffer.edit(range, &text, now, |s| {
            (!self.numeric || Number::accepts(s)) && self.validator.as_ref().is_none_or(|validate| validate(s, cx))
        });
        self.updated(changed, window, cx);
    }

    fn commit_mark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_composing() {
            let changed = self.buffer.unmark(|s| {
                (!self.numeric || Number::accepts(s)) && self.validator.as_ref().is_none_or(|validate| validate(s, cx))
            });
            self.updated(changed, window, cx);
        }
    }
}

impl InputState {
    /// A protected field never exports its text, including when temporarily revealed.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self.sensitive = masked;
        self
    }

    /// True while password glyphs hide the contents.
    pub fn is_masked(&self) -> bool {
        self.masked
    }

    /// Toggle visual disclosure, keeping clipboard and accessibility protection.
    pub fn toggle_masked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled && self.sensitive {
            self.masked = !self.masked;
            self.layout = None;
            self.focus(window, cx);
            self.activity(cx);
        }
    }
}

impl TextareaState {
    /// Emit [InputEvent::PressEnter] on Command+Enter (macOS) or Ctrl+Enter
    /// instead of inserting a newline. Plain and Shift+Enter still insert newlines.
    /// This is off by default and never intercepts an active input method.
    pub fn submit_on_secondary_enter(mut self, enabled: bool) -> Self {
        self.submit_on_secondary_enter = enabled;
        self
    }

    /// Number of visible text rows before scrolling. Defaults to two.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }
}

#[cfg(test)]
mod tests;
