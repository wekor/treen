//! One flex item for a single-line label and its smaller count.

use std::{borrow::Cow, slice};

use crate::ActiveTheme as _;
use gpui::*;

#[derive(IntoElement)]
pub(super) struct TabLabel {
    pub text: SharedString,
    pub count: Option<usize>,
    pub gap: Pixels,
    pub rtl: bool,
}

impl RenderOnce for TabLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut style = window.text_style();
        let label = Line::new(self.text, &style, window);
        let count = self.count.map(|value| {
            style.font_size = rems(0.75).into();
            style.color = cx.theme().muted_foreground;
            Line::new(value.to_string().into(), &style, window)
        });
        let count_width = count.as_ref().map_or(px(0.), |line| line.width.ceil());
        let gap = if count.is_some() { self.gap } else { px(0.) };
        let width = label.width.ceil() + gap + count_width + cx.theme().space().xs * 2.;
        crate::style::graphic::rectangle(size(width.into(), relative(1.).into()), move |bounds, window, cx| {
            if !bounds.intersects(&window.content_mask().bounds) {
                return;
            }
            // Center each run in the space left by the other. Reserve the full
            // count first, then use the actual width of the ellipsized label.
            let mut paint = |line: &Line, reserved: Pixels, reserve_left: bool| {
                let mut slot = bounds;
                slot.size.width -= reserved;
                if reserve_left {
                    slot.origin.x += reserved;
                }
                line.paint_centered(slot, style.text_align, window, cx)
            };
            let label_width = paint(&label, count_width + gap, self.rtl);
            if let Some(count) = &count {
                let reserved = if label_width > px(0.) {
                    label_width + gap
                } else {
                    px(0.)
                };
                paint(count, reserved, !self.rtl);
            }
        })
    }
}

struct Line {
    text: SharedString,
    run: TextRun,
    font_size: Pixels,
    width: Pixels,
}

impl Line {
    fn new(text: SharedString, style: &TextStyle, window: &Window) -> Self {
        let run = style.to_run(text.len());
        let font_size = style.font_size.to_pixels(window.rem_size());
        let layout = window
            .text_system()
            .layout_line(&text, font_size, slice::from_ref(&run), None);
        Self {
            text,
            run,
            font_size,
            width: layout.width,
        }
    }

    fn paint_centered(&self, bounds: Bounds<Pixels>, align: TextAlign, window: &mut Window, cx: &mut App) -> Pixels {
        let available = bounds.size.width;
        if available <= px(0.) {
            return px(0.);
        }
        let runs = slice::from_ref(&self.run);
        // The slot has already been snapped to device pixels. Keep glyphs that
        // round to its edge, including a final grapheme next to the ellipsis.
        let limit = available + px(0.5 / window.scale_factor());
        let truncate = self.width > limit;
        let (text, runs) = if truncate {
            cx.text_system()
                .line_wrapper(self.run.font.clone(), self.font_size)
                .truncate_line(self.text.clone(), limit, "…", runs, TruncateFrom::End)
        } else {
            (self.text.clone(), Cow::Borrowed(runs))
        };
        let line = window.text_system().shape_line(text, self.font_size, &runs, None);
        let width = if truncate {
            window.pixel_snap(line.width)
        } else {
            self.width.ceil()
        }
        .min(available);
        let height = window.pixel_snap(self.font_size);
        let origin = window.pixel_snap_point(bounds.center() - point(width * 0.5, height * 0.5));
        let clip = (line.width > available).then_some(ContentMask { bounds });
        window.with_content_mask(clip, |window| {
            let _ = line.paint_background(origin, height, align, Some(width), window, cx);
            let _ = line.paint(origin, height, align, Some(width), window, cx);
        });
        width
    }
}
