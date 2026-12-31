//! Keep hit testing, native candidate rectangles and paint on one GPUI layout.
//! Soft wraps are visual rows, while only hard newlines consume a byte in the document.

use super::*;
use std::cell::Cell;
use std::rc::Rc;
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

#[derive(Default)]
struct Line {
    byte: usize,
    len: usize,
    rows: Cell<Option<usize>>,
    text: Option<WrappedLine>,
}

impl Shape {
    fn wrap(&self, text: SharedString, system: &WindowTextSystem) -> Option<WrappedLine> {
        let run = self.style.to_run(text.len());
        let size = self.style.font_size.to_pixels(self.rem);
        system.shape_text(text, size, &[run], self.width, None).ok()?.pop()
    }
}

pub(super) struct Layout {
    shape: Shape,
    lines: Vec<Line>,
    system: Rc<WindowTextSystem>,
    // Displayed bullet number -> source byte. Empty for ordinary text.
    mask: Vec<usize>,
    height: Pixels,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    offset: Point<Pixels>,
    swipe: OngoingScroll,
    // The vertical offset is relative to the first visible hard line.
    visible: Range<usize>,
    width: Pixels,
}

const BULLET: &str = "•";
const LINES_PER_BLOCK: usize = 128;

impl<const MULTI: bool> TextState<MULTI> {
    /// Window position below the active end of the selection, clamped to the editor viewport.
    pub fn context_menu_position(&self) -> Option<Point<Pixels>> {
        let layout = self.layout.as_ref()?;
        let at = layout.caret_rect(self.buffer.current.selection.head).bottom_left();
        let bounds = layout.bounds;
        Some(point(
            at.x.clamp(bounds.left(), bounds.right()),
            at.y.clamp(bounds.top(), bounds.bottom()),
        ))
    }
}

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
        let system = window.text_system().clone();
        let height = shape.style.line_height_in_pixels(shape.rem);
        let mut mask = Vec::new();
        let mut visible = 0..0;
        let mut lines = Vec::new();
        if let Some(old) = previous.filter(|old| old.can_reuse_lines(&shape)) {
            let (changed, text) = old.changed_lines(&shape.source);
            let first = changed.start;
            let mut byte = old.lines[first].byte;
            visible = old.visible;
            lines = old.lines;
            if first < visible.end && (changed.len() > 1 || text.contains('\n')) {
                // Evict the old viewport before lines move. A plain character
                // edit can retain the glyphs of every neighboring line.
                for line in &mut lines[visible.clone()] {
                    line.text = None;
                }
                visible = visible.start..visible.start;
            }
            lines.splice(
                changed,
                text.split('\n').map(|s| Line {
                    len: s.len(),
                    ..Line::default()
                }),
            );
            visible.start = visible.start.min(lines.len() - 1);
            visible.end = visible.end.min(lines.len());
            for line in &mut lines[first..] {
                line.byte = byte;
                byte += line.len + 1;
            }
        } else if shape.mask {
            mask.extend(shape.source.grapheme_indices(true).map(|(i, _)| i));
            let display = BULLET.repeat(mask.len());
            mask.push(shape.source.len());
            let text = shape.wrap(display.into(), &system)?;
            lines.push(Line {
                len: text.len(),
                text: Some(text),
                ..Line::default()
            });
        } else {
            let mut byte = 0;
            lines.extend(shape.source.split('\n').map(|s| {
                let line = Line {
                    byte,
                    len: s.len(),
                    ..Line::default()
                };
                byte += line.len + 1;
                line
            }));
        }
        let mut layout = Self {
            shape,
            lines,
            system,
            mask,
            height,
            bounds: Bounds::default(),
            origin: Point::default(),
            offset,
            swipe: OngoingScroll::default(),
            visible,
            width: px(0.),
        };
        if layout.shape.width.is_none() {
            layout.load(0);
            layout.width = layout.lines[0].text.as_ref()?.width();
        }
        Some(layout)
    }

    fn wrap(&self, line: &Line) -> Option<WrappedLine> {
        let source = if line.len == self.shape.source.len() {
            self.shape.source.clone()
        } else {
            SharedString::new(&self.shape.source[line.byte..line.byte + line.len])
        };
        self.shape.wrap(source, &self.system)
    }

    fn with_text<T: Default>(&self, line: &Line, f: impl FnOnce(&WrappedLine) -> T) -> T {
        if let Some(text) = &line.text {
            return f(text);
        }
        self.wrap(line).as_ref().map_or_else(T::default, f)
    }

    fn line_height(&self, index: usize) -> Pixels {
        let line = &self.lines[index];
        let rows = line.rows.get().unwrap_or_else(|| {
            let rows = self.with_text(line, |text| 1 + text.wrap_boundaries.len()).max(1);
            line.rows.set(Some(rows));
            rows
        });
        self.height * rows
    }

    // Position queries (including native IME ranges) use exact GPUI wraps. No
    // estimated heights, even when the query crosses the edge of the viewport.
    fn top(&self, index: usize) -> Pixels {
        let first = self.visible.start;
        if index < first {
            -(index..first).map(|i| self.line_height(i)).sum::<Pixels>()
        } else {
            (first..index).map(|i| self.line_height(i)).sum()
        }
    }

    fn line_at_y(&self, mut i: usize, mut y: Pixels) -> (usize, Pixels) {
        while y < px(0.) && i > 0 {
            i -= 1;
            y += self.line_height(i);
        }
        while i + 1 < self.lines.len() && y >= self.line_height(i) {
            y -= self.line_height(i);
            i += 1;
        }
        (i, y)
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
        let index = self.line_index(byte);
        self.origin + point(px(0.), self.top(index)) + self.local_position(index, byte, selection_end)
    }

    fn line_index(&self, byte: usize) -> usize {
        self.lines.partition_point(|l| l.byte <= byte).saturating_sub(1)
    }

    fn local_position(&self, index: usize, byte: usize, selection_end: bool) -> Point<Pixels> {
        let line = &self.lines[index];
        self.with_text(line, |text| {
            self.position_in_line(text, byte - line.byte, selection_end)
        })
    }

    fn wrap_index(&self, text: &WrappedLine, y: Pixels) -> Option<usize> {
        let boundary = text.wrap_boundaries.get((y / self.height).round() as usize)?;
        Some(text.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index)
    }

    fn position_in_line(&self, text: &WrappedLine, index: usize, selection_end: bool) -> Point<Pixels> {
        let index = index.min(text.len());
        let offset = text.position_for_index(index, self.height).unwrap_or_default();
        // GPUI assigns a shared wrap offset to the preceding row. This suits an exclusive selection
        // end, but a hit on the first glyph of the new row must put the caret on that row.
        if !selection_end && self.wrap_index(text, offset.y) == Some(index) {
            point(px(0.), offset.y + self.height)
        } else {
            offset
        }
    }

    pub(super) fn index(&self, at: Point<Pixels>) -> usize {
        self.index_at(at, true)
    }

    pub(super) fn index_at(&self, at: Point<Pixels>, nearest: bool) -> usize {
        let relative = at - self.origin;
        let (index, y) = self.line_at_y(self.visible.start, relative.y);
        self.index_in_line(index, point(relative.x, y), nearest)
    }

    fn index_in_line(&self, index: usize, pos: Point<Pixels>, nearest: bool) -> usize {
        if self.shape.placeholder {
            return 0;
        }
        let line = &self.lines[index];
        let local = self.with_text(line, |text| {
            if pos.y >= text.size(self.height).height {
                text.len()
            } else if nearest {
                text.closest_index_for_position(pos, self.height).unwrap_or_else(|i| i)
            } else {
                text.index_for_position(pos, self.height).unwrap_or_else(|i| i)
            }
        });
        self.source_offset(line.byte + local)
    }

    fn source_offset(&self, i: usize) -> usize {
        if self.shape.mask {
            self.mask
                .get(i / BULLET.len())
                .copied()
                .unwrap_or(self.shape.source.len())
        } else {
            self.shape.source.floor_char_boundary(i)
        }
    }

    // Anchor movement to the caret's own wrapped row. Scrolling can leave the
    // caret far outside the viewport and must not change its preferred column.
    pub(super) fn vertical(&self, head: usize, preferred_x: Option<Pixels>, forward: bool) -> (usize, Pixels) {
        let byte = self.display_offset(head);
        let line = self.line_index(byte);
        let caret = self.local_position(line, byte, false);
        let x = preferred_x.unwrap_or(caret.x);
        let y = caret.y + self.height * if forward { 1.5 } else { -0.5 };
        let (target, y) = self.line_at_y(line, y);
        if y < px(0.) {
            return (0, x);
        }
        (self.index_in_line(target, point(x, y), true), x)
    }

    pub(super) fn rects(&self, range: Range<usize>) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        let start = self.position(range.start);
        let end = if range.is_empty() {
            start
        } else {
            self.endpoint(range.end, true)
        };
        self.row_rects(start, end)
    }

    // A select-all operation only paints the portion that intersects the viewport.
    // Native range queries above still return the full selection.
    fn paint_rects(&self, range: Range<usize>, draw: impl FnMut(Bounds<Pixels>)) {
        let first = self.line_index(self.display_offset(range.start));
        let last = self.line_index(self.display_offset(range.end));
        if self.visible.is_empty() || last < self.visible.start || first >= self.visible.end {
            return;
        }
        let start = if first < self.visible.start {
            self.origin
        } else {
            self.position(range.start)
        };
        let end = if last >= self.visible.end {
            point(
                self.bounds.right(),
                self.origin.y + self.top(self.visible.end) - self.height,
            )
        } else {
            self.endpoint(range.end, true)
        };
        // One hard line can span thousands of wrapped rows. Keep both
        // partially visible edges and preserve the original endpoint widths.
        let first_row = ((self.bounds.top() - start.y) / self.height).floor() as usize;
        let end_row = ((self.bounds.bottom() - start.y) / self.height).ceil() as usize;
        self.row_rects(start, end).take(end_row).skip(first_row).for_each(draw);
    }

    fn row_rects(&self, start: Point<Pixels>, end: Point<Pixels>) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        let rows = ((end.y - start.y) / self.height).round() as usize;
        (0..=rows).map(move |row| {
            let left = if row == 0 { start.x } else { self.origin.x };
            let right = if row == rows { end.x } else { self.bounds.right() };
            self.row_rect(point(left, start.y + self.height * row), right)
        })
    }

    fn row_rect(&self, start: Point<Pixels>, right: Pixels) -> Bounds<Pixels> {
        Bounds::new(start, size((right - start.x).max(px(1.)), self.height))
    }

    pub(super) fn caret_rect(&self, byte: usize) -> Bounds<Pixels> {
        let start = self.position(byte);
        self.row_rect(start, start.x)
    }

    // The IME needs only the selected text on the first visual row. Pass
    // its source byte limit to the native range converter before measuring.
    pub(super) fn first_rect(&self, start: usize, end_byte: impl FnOnce(usize) -> usize) -> Bounds<Pixels> {
        let byte = self.display_offset(start);
        let index = self.line_index(byte);
        let line = &self.lines[index];
        let (local, right) = self.with_text(line, |text| {
            let local = self.position_in_line(text, byte - line.byte, false);
            let row_end = line.byte + self.wrap_index(text, local.y).unwrap_or(text.len());
            let limit = self.source_offset(row_end);
            let end = self.display_offset(end_byte(limit).min(limit));
            let right = if end <= byte {
                local.x
            } else if end == row_end && text.wrap_boundaries.is_empty() {
                text.unwrapped_layout.width
            } else {
                self.position_in_line(text, end - line.byte, true).x
            };
            (local, right)
        });
        let start = self.origin + point(px(0.), self.top(index)) + local;
        self.row_rect(start, self.origin.x + right)
    }

    fn load(&mut self, index: usize) -> Pixels {
        if self.lines[index].text.is_none() {
            self.lines[index].text = self.wrap(&self.lines[index]);
        }
        self.line_height(index)
    }

    fn fit(&mut self, anchor: usize) {
        let old = self.visible.clone();
        let (mut first, mut offset) = self.line_at_y(anchor, self.offset.y);
        offset = offset.max(px(0.));
        let mut end = first;
        let mut covered = -offset;
        while end < self.lines.len() && covered < self.bounds.size.height {
            covered += self.load(end);
            end += 1;
        }
        // At the end, fill unused space from the preceding lines.
        if covered < self.bounds.size.height {
            offset -= self.bounds.size.height - covered;
            while first > 0 && offset < px(0.) {
                first -= 1;
                offset += self.load(first);
            }
        }
        self.visible = first..end;
        for i in old {
            if !self.visible.contains(&i) && !self.shape.mask {
                self.lines[i].text = None;
            }
        }
        self.offset.y = offset.max(px(0.));
        if self.shape.width.is_some() && first == 0 {
            self.width = self.lines[0].text.as_ref().map_or(px(0.), |text| text.width());
        }
        let overflow = self.width - self.bounds.size.width + px(1.);
        self.offset.x = self.offset.x.clamp(px(0.), overflow.max(px(0.)));
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent) -> bool {
        let mut delta = event.delta.pixel_delta(self.height);
        if event.delta.precise() {
            self.swipe.filter(&mut delta, event.touch_phase);
        }
        let first = self.visible.start;
        let offset = self.offset;
        self.offset -= delta;
        self.fit(first);
        self.origin += offset - self.offset;
        first != self.visible.start || self.offset != offset
    }

    fn place(&mut self, bounds: Bounds<Pixels>, center: bool, reveal: Option<usize>) {
        self.bounds = bounds;
        self.origin = bounds.origin;
        if self.shape.width.is_none() {
            self.origin.y += ((bounds.size.height - self.height) / 2.).floor();
            if center {
                self.origin.x += ((bounds.size.width - self.width) / 2.).max(px(0.)).floor();
            }
        }
        let mut anchor = self.visible.start;
        if let Some(head) = reveal {
            let byte = self.display_offset(head);
            let target = self.line_index(byte);
            self.load(target);
            let caret = self.local_position(target, byte, false);
            self.offset.x = self.offset.x.min(caret.x).max(caret.x + px(1.) - bounds.size.width);
            // A distant jump needs only the destination and its neighbors.
            // Every hard line contributes at least one visual row.
            if target < anchor {
                anchor = target;
                self.offset.y = caret.y;
            } else if self.height * (target - anchor) >= self.offset.y + bounds.size.height {
                anchor = target;
                self.offset.y = caret.y + self.height - bounds.size.height;
            } else {
                let y = self.top(target) + caret.y;
                self.offset.y = self.offset.y.min(y).max(y + self.height - bounds.size.height);
            }
        }
        self.fit(anchor);
        self.origin -= self.offset;
    }

    fn paint(&self, window: &mut Window, cx: &mut App) {
        let mut at = self.origin;
        for i in self.visible.clone() {
            if let Some(text) = &self.lines[i].text {
                let _ = text.paint(at, self.height, TextAlign::Left, None, window, cx);
            }
            at.y += self.line_height(i);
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
            layout.paint_rects(range.clone(), |rect| window.paint_quad(fill(rect, colors.selection)));
        }
        layout.paint(window, cx);
        if active && let Some(mark) = self.buffer.marked() {
            layout.paint_rects(mark, |rect| {
                let at = point(rect.left(), rect.bottom() - px(2.));
                window.paint_quad(fill(Bounds::new(at, size(rect.size.width, px(1.))), colors.caret));
            });
        }
        if active
            && window.is_window_active()
            && range.is_empty()
            && layout
                .visible
                .contains(&layout.line_index(layout.display_offset(range.start)))
        {
            let caret = layout.caret_rect(range.start);
            self.paint_caret(caret, colors.caret, window, cx);
        }
    }

    fn paint_caret(&mut self, mut caret: Bounds<Pixels>, color: Hsla, window: &mut Window, cx: &mut Context<Self>) {
        caret.origin.y += px(1.);
        caret.size.height -= px(2.);
        if caret.intersect(&window.content_mask().bounds).is_empty() {
            return;
        }
        // Keep the task through both blink phases. GPUI drops it when the caret leaves the clip
        // or an ancestor stops painting the editor.
        if !self.is_composing() {
            window.with_global_id("caret".into(), |id, window| {
                window.with_element_state(id, |task: Option<Task<()>>, _| {
                    ((), task.unwrap_or_else(|| self.start_blink(cx)))
                });
            });
        }
        if self.caret {
            window.paint_quad(fill(caret, color));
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
                assert_eq!(
                    actual.top(actual.lines.len()),
                    expected.top(expected.lines.len()),
                    "{text:?}"
                );
                assert_eq!(actual.lines.len(), expected.lines.len());
                for (a, b) in actual.lines.iter().zip(&expected.lines) {
                    assert_eq!((a.byte, a.len), (b.byte, b.len));
                    assert_eq!(
                        actual.with_text(a, |line| line.text.clone()),
                        expected.with_text(b, |line| line.text.clone())
                    );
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

    #[test]
    fn jumping_and_selecting_all_only_shape_the_viewport() {
        use gpui::{Bounds, point, size};
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let text = (0..5000).map(|i| format!("行 {i}")).collect::<Vec<_>>().join("\n");
            let mut layout = Layout::shape(multiline(&text, w), None, w).unwrap();
            let bounds = Bounds::new(point(px(10.), px(4.)), size(px(75.), layout.height * 4.));
            for index in [0, 4999, 2400, 3, 4999] {
                let byte = layout.lines[index].byte;
                layout.place(bounds, false, Some(byte));
                assert!(layout.visible.contains(&index));
                assert_eq!(layout.index(layout.position(byte)), byte);
                let mut painted = Vec::new();
                layout.paint_rects(0..text.len(), |rect| painted.push(rect));
                assert_eq!(painted.len(), 4);
                assert_eq!(
                    layout.lines.iter().filter(|line| line.text.is_some()).count(),
                    layout.visible.len()
                );
            }
            let (start, _) = layout.vertical("行".len(), None, false);
            assert_eq!(start, 0);
            assert!(layout.lines[100..2000].iter().all(|line| line.rows.get().is_none()));
            let last = layout.lines.last().unwrap().byte;
            let (above, _) = layout.vertical(last, None, false);
            assert_eq!(above, layout.lines[4998].byte);
            let mut collapsed = Layout::shape(multiline("a\nb", w), Some(layout), w).unwrap();
            collapsed.place(bounds, false, Some(3));
            assert_eq!(collapsed.visible, 0..2);
            assert_eq!(collapsed.position(0), bounds.origin);
        });
    }

    #[test]
    fn selecting_a_wrapped_paragraph_only_paints_intersecting_rows() {
        use gpui::{Bounds, ScrollDelta, ScrollEvent, TouchPhase, point, size};
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let text = "word ".repeat(2000);
            let mut layout = Layout::shape(multiline(&text, w), None, w).unwrap();
            let height = layout.height;
            let bounds = Bounds::new(point(px(10.), px(4.)), size(px(75.), height * 4.));
            layout.place(bounds, false, Some(0));
            let rows = layout.rects(0..text.len()).count();
            assert!(rows > 5);
            for (delta, visible) in [(0., 4), (-0.5, 5), (-(rows as f32), 4)] {
                layout.scroll(&ScrollEvent {
                    delta: ScrollDelta::Pixels(point(px(0.), height * delta)),
                    touch_phase: TouchPhase::Started,
                    ..Default::default()
                });
                for range in [0..text.len(), 2..text.len() - 2, 0..3, text.len() - 3..text.len()] {
                    let expected: Vec<_> = layout
                        .rects(range.clone())
                        .filter(|rect| rect.bottom() > bounds.top() && rect.top() < bounds.bottom())
                        .collect();
                    let mut painted = Vec::new();
                    layout.paint_rects(range.clone(), |rect| painted.push(rect));
                    if range == (0..text.len()) {
                        assert_eq!(painted.len(), visible);
                    }
                    assert_eq!(painted, expected);
                }
            }
        });
    }

    #[test]
    fn first_native_rect_does_not_measure_the_rest_of_the_selection() {
        use gpui::{Bounds, point, size};
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let text = "abc\n".repeat(5000);
            let mut layout = Layout::shape(multiline(&text, w), None, w).unwrap();
            let bounds = Bounds::new(point(px(10.), px(4.)), size(px(75.), layout.height * 4.));
            layout.place(bounds, false, Some(0));
            let first = layout.first_rect(1, |limit| {
                assert_eq!(limit, 3);
                text.len()
            });
            assert_eq!(first.origin, layout.position(1));
            assert_eq!(first.right(), layout.position(3).x);
            assert!(first.right() < bounds.right());
            assert!(
                layout.lines[layout.visible.end..]
                    .iter()
                    .all(|line| line.rows.get().is_none())
            );
            assert_eq!(layout.rects(1..text.len()).next().unwrap().right(), bounds.right());
        });
    }

    #[test]
    fn scrolling_wrapped_lines_matches_full_gpui_layout_in_both_directions() {
        use gpui::{Bounds, ScrollDelta, ScrollEvent, TouchPhase, point, size};
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|w, _| {
            let text =
                "one\n\n中文🙂e\u{301} word word word word word word\nsecond\n第三行\nlong long long long long\nend\n";
            let shape = multiline(text, w);
            let full = w
                .text_system()
                .shape_text(
                    shape.source.clone(),
                    shape.style.font_size.to_pixels(shape.rem),
                    &[shape.style.to_run(text.len())],
                    shape.width,
                    None,
                )
                .unwrap();
            let mut layout = Layout::shape(shape, None, w).unwrap();
            let height = layout.height;
            let bounds = Bounds::new(point(px(10.), px(4.)), size(px(75.), height * 3.5));
            layout.place(bounds, false, Some(0));
            let total = full.iter().map(|line| line.size(height).height).sum::<gpui::Pixels>();
            let mut offset = px(0.);
            for delta in [1., -0.5, -2., -1., -6., 1., -40., -1., 2., 50.] {
                let before = offset;
                offset = (offset - height * delta).clamp(px(0.), total - bounds.size.height);
                let changed = layout.scroll(&ScrollEvent {
                    delta: ScrollDelta::Pixels(point(px(0.), height * delta)),
                    touch_phase: TouchPhase::Started,
                    ..Default::default()
                });
                assert_eq!(changed, before != offset);
                let mut y = bounds.top() - offset;
                let mut byte = 0;
                for line in &full {
                    let pos = point(bounds.left(), y);
                    assert_eq!(layout.position(byte), pos, "offset {offset:?}, line {byte}");
                    assert_eq!(layout.index(pos), byte);
                    y += line.size(height).height;
                    byte += line.len() + 1;
                }
                assert_eq!(layout.rects(0..text.len()).count(), (total / height).round() as usize);
                for (byte, ch) in text.char_indices() {
                    let y = layout.position(byte).y + height / 2.;
                    let row_end = layout.index(point(gpui::Pixels::MAX, y));
                    for end in [byte, byte + ch.len_utf8(), text.len()] {
                        let expected = layout.rects(byte..end.min(row_end)).next().unwrap();
                        assert_eq!(layout.first_rect(byte, |_| end), expected, "range {byte}..{end}");
                    }
                }
            }
        });
    }
}
