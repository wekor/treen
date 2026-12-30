//! Adapter between native UTF-16 ranges and the buffer. IME replacement ranges are
//! document-relative, but the new selection is relative to the new marked string.

use super::*;

fn utf16_len(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    }
}

fn utf16(text: &str, range: Range<usize>) -> Range<usize> {
    let start = utf16_len(&text[..range.start]);
    start..start + utf16_len(&text[range])
}

fn byte_offset(text: &str, units: usize) -> usize {
    // UTF-16 never takes more code units than UTF-8 takes bytes.
    if units >= text.len() {
        return text.len();
    }
    if text.as_bytes()[..units].is_ascii() {
        return units;
    }
    let mut consumed = 0;
    for (i, c) in text.char_indices() {
        if consumed >= units {
            return i;
        }
        consumed += c.len_utf16();
    }
    text.len()
}

fn bytes(text: &str, range: Range<usize>) -> Range<usize> {
    let start = byte_offset(text, range.start);
    let end = if range.end <= range.start {
        start
    } else {
        // The start may be in the middle of a surrogate pair. Convert the
        // absolute end independently in that case as well.
        byte_offset(text, range.end)
    };
    start..end
}

// The IME selects within the original string. Only CRLF pairs shrink during normalization.
fn marked_selection(text: &str, normalized_len: usize, selected: Option<Range<usize>>) -> Range<usize> {
    let Some(selected) = selected else {
        return normalized_len..normalized_len;
    };
    let range = bytes(text, selected);
    if normalized_len == text.len() {
        return range;
    }
    let offset = |i| i - text[..i].matches("\r\n").count();
    offset(range.start)..offset(range.end)
}

impl<const MULTI: bool> TextState<MULTI> {
    fn native_target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range.map_or_else(|| self.buffer.target(), |r| bytes(&self.buffer.current.text, r))
    }
}

impl<const MULTI: bool> EntityInputHandler for TextState<MULTI> {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text = &self.buffer.current.text;
        let span = bytes(text, range);
        let actual = utf16(text, span.clone());
        let result = if self.sensitive {
            "•".repeat(actual.len())
        } else {
            text[span].to_owned()
        };
        *adjusted = Some(actual);
        Some(result)
    }

    fn selected_text_range(
        &mut self,
        ignore_disabled: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let doc = &self.buffer.current;
        (!self.disabled || ignore_disabled).then(|| UTF16Selection {
            range: utf16(&doc.text, doc.selection.range()),
            reversed: doc.selection.head < doc.selection.anchor,
        })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let doc = &self.buffer.current;
        let range = bytes(&doc.text, range);
        let previous = doc.selection;
        let reverse = range.end == previous.anchor || (range.start != previous.anchor && range.end == previous.head);
        let (anchor, head) = if reverse {
            (range.end, range.start)
        } else {
            (range.start, range.end)
        };
        self.select(Selection { anchor, head }, window, cx);
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer.marked().map(|r| utf16(&self.buffer.current.text, r))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_mark(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(self.native_target(range), text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_editable() {
            return;
        }
        if text.is_empty() {
            self.buffer.cancel();
        } else {
            let target = self.native_target(range);
            let normalized = normalize(text, MULTI);
            let selected = marked_selection(text, normalized.len(), selected);
            self.buffer.mark(target, &normalized, selected);
        }
        self.updated(false, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        element: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let Some(layout) = &self.layout else {
            return Some(element);
        };
        let text = &self.buffer.current.text;
        let start = byte_offset(text, range.start);
        if range.is_empty() {
            return Some(layout.caret_rect(start));
        }
        // Only convert the end as far as the first visual row. The last
        // painted layout can predate an edit made in this event.
        Some(layout.first_rect(start, |row_end| {
            byte_offset(text.get(..row_end).unwrap_or(text), range.end)
        }))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some(layout) = &self.layout else { return Vec::new() };
        layout.rects(bytes(&self.buffer.current.text, range)).collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.layout.as_ref()?.index(point);
        let text = &self.buffer.current.text;
        Some(utf16_len(&text[..text.floor_char_boundary(index)]))
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(utf16_len(&self.buffer.current.text))
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        self.is_editable()
    }

    fn text_input_configuration(&mut self, _: &mut Window, _: &mut Context<Self>) -> TextInputConfiguration {
        TextInputConfiguration {
            autocorrect: false,
            suggestions: self.is_editable() && !self.numeric && !self.sensitive,
            input_action: if MULTI {
                TextInputAction::Enter
            } else {
                TextInputAction::Done
            },
            ..TextInputConfiguration::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{byte_offset, bytes, marked_selection, normalize, utf16};

    #[test]
    fn marked_offsets_follow_normalized_prefixes_including_split_crlf_pairs() {
        let text = "🙂\r\n行\r\ne\u{301}";
        let len = normalize(text, true).len();
        for (i, _) in text.char_indices() {
            let prefix = &text[..i];
            let start = prefix.encode_utf16().count();
            let range = marked_selection(text, len, Some(start..usize::MAX));
            assert_eq!(range, normalize(prefix, true).len()..len);
        }
        assert_eq!(marked_selection(text, len, None), len..len);
    }

    #[test]
    fn native_offsets_match_scalar_boundaries_before_and_after_non_ascii_text() {
        for text in ["", "line\nline", "开始🙂", "hello\n🙂e\u{301}行\nend"] {
            let mut units = 0;
            for (byte, ch) in text.char_indices() {
                let next = byte + ch.len_utf8();
                assert_eq!(utf16(text, byte..next), units..units + ch.len_utf16());
                assert_eq!(byte_offset(text, units), byte);
                if ch.len_utf16() == 2 {
                    assert_eq!(bytes(text, units + 1..units + 2), next..next);
                }
                units += ch.len_utf16();
            }
            assert_eq!(bytes(text, units..usize::MAX), text.len()..text.len());
        }
    }
}
