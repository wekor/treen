//! A single track with a shared scale for all segments and an optional target tick.

use gpui::*;

use super::ChartFill;
use super::parts::{TooltipAnchor, place_tooltip};
use super::slices::SlicePlot;
use crate::ActiveTheme as _;

/// Keep the original filled extent whenever it can accommodate all requested
/// minima. Only the excess above each minimum contributes room for gaps.
pub(super) fn space_segments(ends: &mut [f32], width: Pixels, min_length: Pixels, gap: Pixels) -> f32 {
    if ends.is_empty() || width <= px(0.) || (gap <= px(0.) && min_length <= px(0.)) {
        return 0.;
    }
    let count = ends.len() as f32;
    let min = (min_length / width).min(1. / count);
    let filled = ends[ends.len() - 1].max(count * min).min(1.);
    let room = (filled - count * min).max(0.);
    let gap = if count > 1. {
        (gap / width).min(room / count)
    } else {
        0.
    };
    let mut previous = 0.;
    let mut extra = 0.;
    for &end in ends.iter() {
        extra += (end - previous - min).max(0.);
        previous = end;
    }
    let scale = if extra > 0. {
        (room - gap * (count - 1.)) / extra
    } else {
        0.
    };
    previous = 0.;
    let mut start = 0.;
    for end in ends.iter_mut() {
        let length = min + (*end - previous - min).max(0.) * scale;
        previous = *end;
        *end = (start + length).min(filled);
        start = *end + gap;
    }
    ends[ends.len() - 1] = filled;
    gap
}

impl SlicePlot {
    pub(super) fn place_segment_tooltip(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        if let (Some(tooltip), Some(index)) = (self.tooltip.take(), self.active) {
            let (from, to) = self.turns(index);
            let x = bounds.left() + bounds.size.width * ((from + to) / 2.);
            place_tooltip(
                tooltip,
                TooltipAnchor::Above(x).position(self.tooltip_position, bounds),
                cx.theme().space().s8,
                bounds,
                window,
                cx,
            );
        }
    }

    pub(super) fn paint_segments(
        &self,
        bounds: Bounds<Pixels>,
        track: Hsla,
        tick: Option<(f32, Hsla)>,
        window: &mut Window,
    ) {
        let width = bounds.size.width;
        let height = bounds.size.height;
        if width <= px(0.) || height <= px(0.) {
            return;
        }
        let radius = width.min(height) / 2.;
        ChartFill::solid(track).paint(bounds, Corners::all(radius), window);
        let x = |fraction| bounds.left() + width * fraction;
        let filled = self.ends.last().copied().unwrap_or_default() * self.progress;
        let marks = (0..self.ends.len()).filter_map(|index| {
            let fill = self.fills.at(index);
            let (from, to) = self.turns(index);
            let to = to.min(filled);
            if from >= to {
                return None;
            }
            let segment = Bounds::from_corners(point(x(from), bounds.top()), point(x(to), bounds.bottom()));
            let radius = radius.min(segment.size.width / 2.);
            let left = if from == 0. { radius } else { px(0.) };
            let right = if index + 1 == self.ends.len() { radius } else { px(0.) };
            let corners = Corners {
                top_left: left,
                bottom_left: left,
                top_right: right,
                bottom_right: right,
            };
            Some((fill, segment, corners))
        });
        ChartFill::paint_disjoint(marks, window);
        if let Some((at, color)) = tick {
            let stroke = px(2.).min(width);
            let left = (x(at) - stroke / 2.).max(bounds.left()).min(bounds.right() - stroke);
            let rule = Bounds::new(point(left, bounds.top() - px(3.)), size(stroke, height + px(6.)));
            ChartFill::solid(color).paint(rule, Corners::all(stroke / 2.), window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::space_segments;
    use gpui::px;

    #[test]
    fn tiny_parts_borrow_space_without_moving_the_end_or_exceeding_the_track() {
        let mut ends = [0.001, 0.5, 0.501];
        let gap = space_segments(&mut ends, px(100.), px(3.), px(2.));
        assert_eq!(gap, 0.02);
        assert_eq!(ends[0], 0.03);
        assert!((ends[2] - ends[1] - gap - 0.03).abs() < 1e-6);
        assert_eq!(ends[2], 0.501);
        let mut narrow = [0.01, 0.02];
        assert_eq!(space_segments(&mut narrow, px(5.), px(10.), px(4.)), 0.);
        assert_eq!(narrow, [0.5, 1.]);
    }
}
