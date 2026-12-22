//! Editing offsets are UTF-8 byte boundaries. Native ranges cross the UTF-16 boundary only in native.rs.

use gpui::SharedString;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub(super) fn at(index: usize) -> Self {
        Self {
            anchor: index,
            head: index,
        }
    }

    pub(super) fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

#[derive(Clone, Default)]
pub(super) struct Snapshot {
    pub text: SharedString,
    pub selection: Selection,
}

impl Snapshot {
    pub(super) fn previous(&self, word: bool) -> usize {
        let left = &self.text[..self.selection.head];
        if word {
            left.unicode_word_indices().next_back().map_or(0, |(i, _)| i)
        } else {
            left.grapheme_indices(true).next_back().map_or(0, |(i, _)| i)
        }
    }

    pub(super) fn next(&self, word: bool) -> usize {
        let head = self.selection.head;
        let right = &self.text[head..];
        if word {
            right
                .unicode_word_indices()
                .next()
                .map_or(self.text.len(), |(i, word)| head + i + word.len())
        } else {
            head + right.graphemes(true).next().map_or(0, str::len)
        }
    }

    pub(super) fn word_at(&self, index: usize) -> Selection {
        self.text
            .split_word_bound_indices()
            .find(|(start, word)| index < start + word.len())
            .map_or(Selection::at(index), |(anchor, word)| Selection {
                anchor,
                head: anchor + word.len(),
            })
    }

    pub(super) fn line_at(&self, index: usize) -> Selection {
        Selection {
            anchor: self.text[..index].rfind('\n').map_or(0, |i| i + 1),
            head: self.text[index..].find('\n').map_or(self.text.len(), |i| index + i),
        }
    }
}

#[derive(Default)]
struct History {
    entries: VecDeque<Snapshot>,
    bytes: usize,
}

impl History {
    fn push(&mut self, snapshot: Snapshot) {
        const MAX_BYTES: usize = 2 * 1024 * 1024;
        self.bytes += snapshot.text.len();
        self.entries.push_back(snapshot);
        while self.entries.len() > 100 || self.bytes > MAX_BYTES {
            let Some(first) = self.entries.pop_front() else { break };
            self.bytes -= first.text.len();
        }
    }

    fn pop(&mut self) -> Option<Snapshot> {
        let last = self.entries.pop_back()?;
        self.bytes -= last.text.len();
        Some(last)
    }
}

struct Composition {
    original: Snapshot,
    marked: Range<usize>,
}

#[derive(Default)]
pub(super) struct Buffer {
    pub current: Snapshot,
    composing: Option<Composition>,
    undo: History,
    redo: History,
    last_typed_at: Option<Instant>,
}

pub(super) fn normalize(text: &str, multiline: bool) -> Cow<'_, str> {
    if text.contains(['\r', '\n']) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        return Cow::Owned(if multiline { text } else { text.replace('\n', " ") });
    }
    Cow::Borrowed(text)
}

impl Buffer {
    pub(super) fn reset(&mut self, text: SharedString, multiline: bool) {
        let text = match normalize(&text, multiline) {
            Cow::Borrowed(_) => text,
            Cow::Owned(s) => s.into(),
        };
        let head = if multiline { 0 } else { text.len() };
        *self = Self {
            current: Snapshot {
                text,
                selection: Selection::at(head),
            },
            ..Self::default()
        };
    }

    pub(super) fn committed(&self) -> &SharedString {
        self.composing.as_ref().map_or(&self.current.text, |c| &c.original.text)
    }

    pub(super) fn marked(&self) -> Option<Range<usize>> {
        self.composing.as_ref().map(|c| c.marked.clone())
    }

    pub(super) fn target(&self) -> Range<usize> {
        self.marked().unwrap_or_else(|| self.current.selection.range())
    }

    pub(super) fn select(&mut self, selection: Selection) {
        self.current.selection = selection;
        self.last_typed_at = None;
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        let old = &self.current.text;
        let mut next = String::with_capacity(old.len() - range.len() + text.len());
        next.push_str(&old[..range.start]);
        next.push_str(text);
        next.push_str(&old[range.end..]);
        self.current = Snapshot {
            text: next.into(),
            selection: Selection::at(range.start + text.len()),
        };
    }

    pub(super) fn mark(&mut self, range: Range<usize>, text: &str, selected: Range<usize>) {
        let start = range.start;
        let original = self.original();
        self.replace(range, text);
        self.select(Selection {
            anchor: start + selected.start,
            head: start + selected.end,
        });
        self.composing = Some(Composition {
            original,
            marked: start..start + text.len(),
        });
    }

    fn original(&mut self) -> Snapshot {
        self.composing
            .take()
            .map_or_else(|| self.current.clone(), |c| c.original)
    }

    pub(super) fn cancel(&mut self) {
        if let Some(c) = self.composing.take() {
            self.current = c.original;
        }
    }

    // A conversion may rewrite its marked span many times. Only its final text enters history.
    pub(super) fn edit(
        &mut self,
        range: Range<usize>,
        text: &str,
        now: Instant,
        validate: impl FnOnce(&str) -> bool,
    ) -> bool {
        let typing = self.composing.is_none()
            && range.is_empty()
            && range == self.current.selection.range()
            && !text.contains('\n')
            && text.graphemes(true).take(2).count() == 1;
        let before = self.original();
        self.replace(range, text);
        self.record(before, typing.then_some(now), validate)
    }

    pub(super) fn unmark(&mut self, validate: impl FnOnce(&str) -> bool) -> bool {
        let Some(c) = self.composing.take() else { return false };
        self.record(c.original, None, validate)
    }

    fn record(&mut self, before: Snapshot, typed_at: Option<Instant>, validate: impl FnOnce(&str) -> bool) -> bool {
        if !validate(&self.current.text) {
            self.current = before;
            return false;
        }
        if before.text == self.current.text {
            return false;
        }
        let continues_typing = self
            .last_typed_at
            .zip(typed_at)
            .is_some_and(|(last, now)| now.saturating_duration_since(last) < Duration::from_millis(750));
        if !continues_typing {
            self.undo.push(before);
        }
        self.last_typed_at = typed_at;
        self.redo = History::default();
        true
    }

    pub(super) fn undo(&mut self, redo: bool) -> bool {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(snapshot) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.current, snapshot));
        self.last_typed_at = None;
        true
    }
}
