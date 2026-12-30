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
    fn replace(&mut self, range: Range<usize>, text: &str) {
        let old = &self.text;
        if range.len() == old.len() {
            *self = Self {
                text: SharedString::new(text),
                selection: Selection::at(text.len()),
            };
            return;
        }
        let mut next = String::with_capacity(old.len() - range.len() + text.len());
        next.push_str(&old[..range.start]);
        next.push_str(text);
        next.push_str(&old[range.end..]);
        *self = Self {
            text: next.into(),
            selection: Selection::at(range.start + text.len()),
        };
    }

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

// Apply the inverse replacement to undo an edit. Its inverse becomes the redo
// entry, so neither stack needs to retain an entire document per keystroke.
struct Restore {
    range: Range<usize>,
    text: SharedString,
    selection: Selection,
}

impl Restore {
    fn new(before: &Snapshot, replaced: Range<usize>, inserted: usize) -> Self {
        let start = replaced.start;
        let text = if replaced.len() == before.text.len() {
            before.text.clone()
        } else {
            SharedString::new(&before.text[replaced])
        };
        Self {
            range: start..start + inserted,
            text,
            selection: before.selection,
        }
    }
}

#[derive(Default)]
struct History {
    entries: VecDeque<Restore>,
    bytes: usize,
}

impl History {
    fn push(&mut self, edit: Restore) {
        const MAX_BYTES: usize = 2 * 1024 * 1024;
        self.bytes += edit.text.len();
        self.entries.push_back(edit);
        while self.entries.len() > 100 || self.bytes > MAX_BYTES {
            let Some(first) = self.entries.pop_front() else { break };
            self.bytes -= first.text.len();
        }
    }

    fn pop(&mut self) -> Option<Restore> {
        let last = self.entries.pop_back()?;
        self.bytes -= last.text.len();
        Some(last)
    }
}

struct Composition {
    original: Snapshot,
    // A conversion may move its marked span. Track the union in original coordinates.
    replaced: Range<usize>,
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
    if text.contains('\r') || (!multiline && text.contains('\n')) {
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

    pub(super) fn mark(&mut self, range: Range<usize>, text: &str, selected: Range<usize>) {
        let start = range.start;
        let (original, replaced) = self.before_edit(range.clone());
        self.current.replace(range, text);
        self.select(Selection {
            anchor: start + selected.start,
            head: start + selected.end,
        });
        self.composing = Some(Composition {
            original,
            replaced,
            marked: start..start + text.len(),
        });
    }

    fn before_edit(&mut self, range: Range<usize>) -> (Snapshot, Range<usize>) {
        let Some(c) = self.composing.take() else {
            return (self.current.clone(), range);
        };
        // Only the prefix and suffix left untouched by every replacement
        // can be excluded from the undo entry.
        let prefix = c.replaced.start.min(range.start);
        let len = c.original.text.len();
        let suffix = (len - c.replaced.end).min(self.current.text.len() - range.end);
        (c.original, prefix..len - suffix)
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
        let (before, replaced) = self.before_edit(range.clone());
        self.current.replace(range, text);
        self.record(before, replaced, typing.then_some(now), validate)
    }

    pub(super) fn unmark(&mut self, validate: impl FnOnce(&str) -> bool) -> bool {
        let Some(c) = self.composing.take() else { return false };
        self.record(c.original, c.replaced, None, validate)
    }

    fn record(
        &mut self,
        before: Snapshot,
        replaced: Range<usize>,
        typed_at: Option<Instant>,
        validate: impl FnOnce(&str) -> bool,
    ) -> bool {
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
        let inserted = self.current.text.len() - (before.text.len() - replaced.len());
        if continues_typing
            && let Some(last) = self.undo.entries.back_mut()
            && last.range.end == replaced.start
        {
            last.range.end += inserted;
        } else {
            self.undo.push(Restore::new(&before, replaced, inserted));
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
        let Some(edit) = from.pop() else { return false };
        let inverse = Restore::new(&self.current, edit.range.clone(), edit.text.len());
        if edit.range.len() == self.current.text.len() {
            self.current.text = edit.text;
        } else {
            self.current.replace(edit.range, &edit.text);
        }
        self.current.selection = edit.selection;
        to.push(inverse);
        self.last_typed_at = None;
        true
    }
}
