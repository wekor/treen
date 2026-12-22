//! Keep hit testing, native candidate rectangles and paint on one GPUI layout.
//! Soft wraps are visual rows, while only hard newlines consume a byte in the document.

use super::*;
use unicode_segmentation::UnicodeSegmentation;

#[derive(PartialEq)]
struct Shape {
    source: SharedString,
    placeholder: bool,
    mask: bool,
    style: TextStyle,
    rem: Pixels,
    width: Option<Pixels>,
}

struct Line {
    text: WrappedLine,
    byte: usize,
    row: usize,
}

pub(super) struct Layout {
    shape: Shape,
    lines: Vec<Line>,
    // Displayed bullet number -> source byte. Empty for ordinary text.
    mask: Vec<usize>,
    height: Pixels,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    offset: Point<Pixels>,
    swipe: OngoingScroll,
    extent: Point<Pixels>,
}

const BULLET: &str = "•";
const LINES_PER_BLOCK: usize = 128;

impl Layout {
    fn can_reuse_lines(&self, next: &Shape) -> bool {
        self.lines.len() > 1
            && next.width.is_some()
            && self.shape.width == next.width
            && self.shape.style == next.style
            && self.shape.rem == next.rem
            && !self.shape.placeholder
            && !next.placeholder
            && !self.shape.mask
            && !next.mask
    }

    // Keep whole hard lines on either side of the edit. Include the adjacent newline in
    // each comparison so splitting, joining and editing empty lines cannot reuse a partial line.
    fn changed_lines<'a>(&self, mut text: &'a str) -> (Range<usize>, &'a str) {
        let old = &self.shape.source;
        let mut changed = 0..self.lines.len();
        // Compare contiguous blocks before checking individual lines. This avoids
        // touching every WrappedLine in a long document for a local edit.
        let mut end = old.len();
        for step in [LINES_PER_BLOCK, 1] {
            while changed.len() > step {
                let start = self.lines[changed.start].byte;
                let next = self.lines[changed.start + step].byte;
                let Some(rest) = text.strip_prefix(&old[start..next]) else {
                    break;
                };
                text = rest;
                changed.start += step;
            }
            while changed.len() > step {
                let start = self.lines[changed.end - step].byte - 1;
                let Some(rest) = text.strip_suffix(&old[start..end]) else {
                    break;
                };
                text = rest;
                end = start;
                changed.end -= step;
            }
        }
        (changed, text)
    }

    fn shape(shape: Shape, previous: Option<Self>, window: &Window) -> Option<Self> {
        let offset = previous.as_ref().map_or(Point::default(), |l| l.offset);
        let mut mask = Vec::new();
        let mut lines = Vec::new();
        let mut changed = 0..0;
        let text = if shape.mask {
            mask.extend(shape.source.grapheme_indices(true).map(|(i, _)| i));
            let display = BULLET.repeat(mask.len());
            mask.push(shape.source.len());
            display.into()
        } else if let Some(old) = previous.filter(|old| old.can_reuse_lines(&shape)) {
            let (range, text) = old.changed_lines(&shape.source);
            changed = range;
            lines = old.lines;
            SharedString::new(text)
        } else {
            shape.source.clone()
        };
        let height = shape.style.line_height_in_pixels(shape.rem);
        let size = shape.style.font_size.to_pixels(shape.rem);
        let run = shape.style.to_run(text.len());
        let shaped = window
            .text_system()
            .shape_text(text, size, &[run], shape.width, None)
            .ok()?;
        // A single edit can shift both UTF-8 offsets and soft-wrap rows in the suffix.
        let first = changed.start;
        let (mut byte, mut row) = lines.get(first).map_or((0, 0), |line| (line.byte, line.row));
        lines.splice(changed, shaped.into_iter().map(|text| Line { text, byte: 0, row: 0 }));
        for line in &mut lines[first..] {
            line.byte = byte;
            line.row = row;
            byte += line.text.len() + 1;
            row += 1 + line.text.wrap_boundaries.len();
        }
        let width = lines.first()?.text.width();
        Some(Self {
            shape,
            lines,
            mask,
            height,
            bounds: Bounds::default(),
            origin: Point::default(),
            offset,
            swipe: OngoingScroll::default(),
            extent: point(width, height * row),
        })
    }

    fn display_offset(&self, byte: usize) -> usize {
        if self.shape.placeholder {
            0
        } else if self.shape.mask {
            self.mask.partition_point(|&i| i < byte) * BULLET.len()
        } else {
            byte.min(self.shape.source.len())
        }
    }

    pub(super) fn position(&self, byte: usize) -> Point<Pixels> {
        self.endpoint(byte, false)
    }

    fn endpoint(&self, byte: usize, selection_end: bool) -> Point<Pixels> {
        let byte = self.display_offset(byte);
        let line = &self.lines[self.lines.partition_point(|l| l.byte <= byte).saturating_sub(1)];
        let index = (byte - line.byte).min(line.text.len());
        let mut offset = line.text.position_for_index(index, self.height).unwrap_or_default();
        // GPUI assigns a shared wrap offset to the preceding row. This suits an exclusive selection
        // end, but a hit on the first glyph of the new row must put the caret on that row.
        if !selection_end
            && let Some(boundary) = line.text.wrap_boundaries.get((offset.y / self.height).round() as usize)
            && line.text.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index == index
        {
            offset = point(px(0.), offset.y + self.height);
        }
        self.origin + point(px(0.), self.height * line.row) + offset
    }

    pub(super) fn index(&self, at: Point<Pixels>) -> usize {
        if self.shape.placeholder {
            return 0;
        }
        let relative = at - self.origin;
        let row = (relative.y / self.height) as usize;
        let line = &self.lines[self.lines.partition_point(|l| l.row <= row).saturating_sub(1)];
        let pos = relative - point(px(0.), self.height * line.row);
        let local = if pos.y >= line.text.size(self.height).height {
            line.text.len()
        } else {
            line.text
                .closest_index_for_position(pos, self.height)
                .unwrap_or_else(|i| i)
        };
        let i = line.byte + local;
        if self.shape.mask {
            self.mask
                .get(i / BULLET.len())
                .copied()
                .unwrap_or(self.shape.source.len())
        } else {
            self.shape.source.floor_char_boundary(i)
        }
    }

    pub(super) fn vertical(&self, head: usize, x: Option<Pixels>, forward: bool) -> usize {
        let p = self.position(head);
        let y = p.y + self.height * if forward { 1.5 } else { -0.5 };
        if y < self.origin.y {
            return 0;
        }
        self.index(point(x.unwrap_or(p.x), y))
    }

    pub(super) fn rects(&self, range: Range<usize>) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        let start = self.position(range.start);
        let end = if range.is_empty() {
            start
        } else {
            self.endpoint(range.end, true)
        };
        let rows = ((end.y - start.y) / self.height).round() as usize;
        (0..=rows).map(move |row| {
            let left = if row == 0 { start.x } else { self.origin.x };
            let right = if row == rows { end.x } else { self.bounds.right() };
            Bounds::new(
                point(left, start.y + self.height * row),
                size((right - left).max(px(1.)), self.height),
            )
        })
    }

    pub(super) fn first_rect(&self, range: Range<usize>) -> Bounds<Pixels> {
        self.rects(range).next().unwrap_or(self.bounds)
    }

    fn clamp(&self, offset: Point<Pixels>) -> Point<Pixels> {
        let overflow = self.extent - point(self.bounds.size.width - px(1.), self.bounds.size.height);
        point(
            offset.x.clamp(px(0.), overflow.x.max(px(0.))),
            offset.y.clamp(px(0.), overflow.y.max(px(0.))),
        )
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent) -> bool {
        let mut delta = event.delta.pixel_delta(self.height);
        if event.delta.precise() {
            self.swipe.filter(&mut delta, event.touch_phase);
        }
        let offset = self.clamp(self.offset - delta);
        self.origin += self.offset - offset;
        let changed = self.offset != offset;
        self.offset = offset;
        changed
    }

    fn place(&mut self, bounds: Bounds<Pixels>, center: bool, reveal: Option<usize>) {
        self.bounds = bounds;
        self.origin = bounds.origin;
        if self.shape.width.is_none() {
            self.origin.y += ((bounds.size.height - self.height) / 2.).floor();
            if center {
                self.origin.x += ((bounds.size.width - self.extent.x) / 2.).max(px(0.)).floor();
            }
        }
        if let Some(head) = reveal {
            let caret = self.position(head) - self.origin;
            self.offset.x = self.offset.x.min(caret.x).max(caret.x + px(1.) - bounds.size.width);
            self.offset.y = self
                .offset
                .y
                .min(caret.y)
                .max(caret.y + self.height - bounds.size.height);
        }
        self.offset = self.clamp(self.offset);
        self.origin -= self.offset;
    }

    fn paint(&self, window: &mut Window, cx: &mut App) {
        let first = (self.offset.y / self.height) as usize;
        let skip = self.lines.partition_point(|l| l.row <= first).saturating_sub(1);
        for line in &self.lines[skip..] {
            let at = self.origin + point(px(0.), self.height * line.row);
            if at.y >= self.bounds.bottom() {
                break;
            }
            let _ = line.text.paint(at, self.height, TextAlign::Left, None, window, cx);
        }
    }
}

impl<const MULTI: bool> TextState<MULTI> {
    pub(super) fn paint(
        &mut self,
        bounds: Bounds<Pixels>,
        colors: EditorStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let doc = &self.buffer.current;
        let placeholder = doc.text.is_empty();
        let mut style = window.text_style();
        if placeholder {
            style.color = colors.placeholder;
        }
        let shape = Shape {
            source: if placeholder {
                self.placeholder.clone()
            } else {
                doc.text.clone()
            },
            placeholder,
            mask: self.masked && !placeholder,
            style,
            rem: window.rem_size(),
            width: MULTI.then_some(bounds.size.width.max(px(1.))),
        };
        if self.layout.as_ref().is_none_or(|l| l.shape != shape) {
            self.layout = Layout::shape(shape, self.layout.take(), window);
            self.reveal = true;
        }
        let Some(layout) = &mut self.layout else { return };
        let active = !self.disabled && self.focus.is_focused(window);
        let reveal = self.reveal || layout.bounds.size != bounds.size;
        layout.place(bounds, self.numeric, reveal.then_some(doc.selection.head));
        self.reveal = false;
        let range = doc.selection.range();
        if active && !range.is_empty() {
            for rect in layout.rects(range.clone()) {
                window.paint_quad(fill(rect, colors.selection));
            }
        }
        layout.paint(window, cx);
        if active && let Some(mark) = self.buffer.marked() {
            for rect in layout.rects(mark) {
                let at = point(rect.left(), rect.bottom() - px(2.));
                window.paint_quad(fill(Bounds::new(at, size(rect.size.width, px(1.))), colors.caret));
            }
        }
        if active && window.is_window_active() && self.caret && range.is_empty() {
            let mut caret = layout.first_rect(range);
            caret.origin.y += px(1.);
            caret.size.height -= px(2.);
            window.paint_quad(fill(caret, colors.caret));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LINES_PER_BLOCK, Layout, Shape};
    use gpui::{SharedString, TestAppContext, Window, px};

    fn multiline(text: &str, window: &Window) -> Shape {
        Shape {
            source: SharedString::new(text),
            placeholder: false,
            mask: false,
            style: window.text_style(),
            rem: window.rem_size(),
            width: Some(px(75.)),
        }
    }

    #[test]
    fn an_edit_only_reshapes_the_changed_hard_lines() {
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let text = (0..5000).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n");
            let layout = Layout::shape(multiline(&text, w), None, w).unwrap();
            let extended = format!("{text}a");
            assert!(layout.can_reuse_lines(&multiline(&extended, w)));
            assert_eq!(layout.changed_lines(&extended), (4999..5000, "Line 4999a"));
            let middle = text.replace("Line 1234\nLine 1235", "你🙂\n\n好");
            assert_eq!(layout.changed_lines(&middle), (1234..1236, "你🙂\n\n好"));
            let first = LINES_PER_BLOCK;
            let last = layout.lines.len() - LINES_PER_BLOCK;
            for i in [0, first - 1, first, first + 1, last - 1, last, last + 1] {
                let edit = text.replacen(&format!("Line {i}\n"), "🙂\n新\n", 1);
                assert_eq!(layout.changed_lines(&edit), (i..i + 1, "🙂\n新"));
            }
            let mut next = multiline(&middle, w);
            next.width = Some(px(140.));
            assert!(!layout.can_reuse_lines(&next));
            next.width = layout.shape.width;
            next.placeholder = true;
            assert!(!layout.can_reuse_lines(&next));
            next.placeholder = false;
            next.rem += px(1.);
            assert!(!layout.can_reuse_lines(&next));
        });
    }

    #[test]
    fn incremental_layout_matches_full_layout_when_rows_move() {
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let mut previous = None;
            for text in [
                "一\n🙂e\u{301}\nlast\n",
                "一\nword word word word word word\n🙂e\u{301}\nlast\n",
                "一\n\n🙂e\u{301}\nlast\n",
                "一🙂e\u{301}\nlast\n",
                "\n一🙂e\u{301}\nlast\n\n",
                "\n一🙂e\u{301}\nlast",
                "last\nlast\nlast",
                "last\nlast",
                "\n",
                "\n\n",
                "only one",
            ] {
                let actual = Layout::shape(multiline(text, w), previous.take(), w).unwrap();
                let expected = Layout::shape(multiline(text, w), None, w).unwrap();
                assert_eq!(actual.extent, expected.extent, "{text:?}");
                assert_eq!(actual.lines.len(), expected.lines.len());
                for (a, b) in actual.lines.iter().zip(&expected.lines) {
                    assert_eq!((a.byte, a.row, &a.text.text), (b.byte, b.row, &b.text.text));
                }
                for byte in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
                    let position = expected.position(byte);
                    assert_eq!(actual.position(byte), position);
                    assert_eq!(actual.index(position), expected.index(position));
                }
                previous = Some(actual);
            }
        });
    }
}
