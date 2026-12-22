use crate::Step;
use gpui::{App, KeyDownEvent, Modifiers, SharedString, Window};

/// Prefix navigation for open menus without a text editor. Matching changes only
/// the active row. The caller handles scrolling, confirmation and focus.
#[derive(Default)]
pub struct Typeahead {
    prefix: String,
    last: Option<std::time::Instant>,
}

impl Typeahead {
    /// Start a new query after closing, changing rows or navigating by other means.
    pub fn clear(&mut self) {
        self.prefix.clear();
        self.last = None;
    }

    /// Return the matching row, consuming only successful text keys. Shift is allowed.
    /// Supply `None` for disabled rows and separators. Repeating one initial cycles
    /// through its matches, while a longer prefix tries the current match first.
    pub fn find(
        &mut self,
        event: &KeyDownEvent,
        len: usize,
        current: Option<usize>,
        label: impl Fn(usize) -> Option<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<usize> {
        let key = &event.keystroke;
        if window.default_prevented() || !key.modifiers.is_subset_of(&Modifiers::shift()) {
            return None;
        }
        let mut chars = key.key_char.as_deref().unwrap_or(&key.key).chars();
        let ch = chars.next()?;
        if chars.next().is_some() || ch.is_control() || ch.is_whitespace() {
            return None;
        }

        let now = cx.background_executor().now();
        if self
            .last
            .is_some_and(|t| now.saturating_duration_since(t) >= std::time::Duration::from_millis(500))
            || self.prefix.chars().eq(ch.to_lowercase())
        {
            self.clear();
        }
        let refining = !self.prefix.is_empty();
        self.prefix.extend(ch.to_lowercase());
        let matches = |i, prefix: &str| {
            label(i).is_some_and(|text| {
                let mut letters = text.trim_start().chars().flat_map(char::to_lowercase);
                prefix.chars().all(|c| letters.next() == Some(c))
            })
        };
        let mut target = current
            .filter(|&i| refining && i < len && matches(i, &self.prefix))
            .or_else(|| Step::Next.cycle(len, current, |i| matches(i, &self.prefix)));
        if target.is_none() && refining {
            // An unrelated initial starts a new search without waiting for the timeout.
            self.prefix.clear();
            self.prefix.extend(ch.to_lowercase());
            target = Step::Next.cycle(len, current, |i| matches(i, &self.prefix));
        }
        if target.is_some() {
            self.last = Some(now);
            window.prevent_default();
            cx.stop_propagation();
        } else {
            self.clear();
        }
        target
    }
}
