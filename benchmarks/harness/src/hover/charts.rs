//! Workloads shared by both chart adapters.

use super::{CHARTS, PANEL_WIDTH, Series};
use gpui::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Line,
    LineReference,
    LineTooltip,
    Bar,
    GradientBar,
    IdentityBar,
    WindowBar,
    WideBar,
    HorizontalBar,
    Area,
    Candle,
    Pie,
    Donut,
    Radar,
    Sankey,
    SankeyLabels,
    Segmented,
}

pub(super) const CASES: &[(&str, Kind, usize)] = &[
    ("line-reference-48", Kind::LineReference, 48),
    ("line-tooltip-48", Kind::LineTooltip, 48),
    ("horizontal-48", Kind::HorizontalBar, 48),
    ("bar-48", Kind::Bar, 48),
    ("bar-gradient-48", Kind::GradientBar, 48),
    ("bar-gradient-192", Kind::GradientBar, 192),
    ("bar-gradient-2048", Kind::GradientBar, 2048),
    ("bar-identity-2048", Kind::IdentityBar, 2048),
    ("bar-window-8192", Kind::WindowBar, 8192),
    ("bar-wide-48", Kind::WideBar, 48),
    ("bar-wide-2048", Kind::WideBar, 2048),
    ("bar-192", Kind::Bar, 192),
    ("bar-2048", Kind::Bar, 2048),
    ("area-48", Kind::Area, 48),
    ("area-2048", Kind::Area, 2048),
    ("candle-48", Kind::Candle, 48),
    ("candle-192", Kind::Candle, 192),
    ("candle-2048", Kind::Candle, 2048),
    ("pie-8", Kind::Pie, 8),
    ("pie-48", Kind::Pie, 48),
    ("donut-8", Kind::Donut, 8),
    ("donut-48", Kind::Donut, 48),
    ("radar-8", Kind::Radar, 8),
    ("radar-24", Kind::Radar, 24),
    ("sankey-10", Kind::Sankey, 10),
    ("sankey-30", Kind::Sankey, 30),
    ("sankey-labels-30", Kind::SankeyLabels, 30),
    ("segmented-8", Kind::Segmented, 8),
    ("segmented-48", Kind::Segmented, 48),
];

/// Mid-prices above and below 60 give the two trends.
pub struct Candle {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

pub fn candle(mid: f64) -> Candle {
    let offset = if mid < 60. { 3. } else { -3. };
    Candle {
        open: mid - offset,
        high: mid + 6.,
        low: mid - 6.,
        close: mid + offset,
    }
}

pub struct Link {
    pub source: usize,
    pub target: usize,
    pub value: f64,
}

impl Series {
    /// Each group of five nodes merges two inputs and splits them again.
    /// Each source has a single outgoing link, so hovering it reads one amount.
    pub fn links(&self) -> impl Iterator<Item = Link> + '_ {
        let (groups, remainder) = self.rows.as_chunks::<5>();
        assert!(remainder.is_empty());
        groups.iter().enumerate().flat_map(|(i, nodes)| {
            let j = 5 * i;
            let (a, b) = (nodes[0].1, nodes[1].1);
            let link = |source, target, value| Link { source, target, value };
            [
                link(j, j + 2, a),
                link(j + 1, j + 2, b),
                link(j + 2, j + 3, b),
                link(j + 2, j + 4, a),
            ]
        })
    }
}

impl Kind {
    pub(super) fn check_mount(self, window: &Window, rows: usize, line_paths: usize) {
        let scene = window.rendered_scene();
        let paths = scene.paths.len();
        let quads = scene.quads.len();
        let count = CHARTS * rows;
        // Candles use the full panel width. For subpixel bands require a
        // wick and body per device column. Bars have a label gutter and
        // some narrow bodies can snap to zero width in GPUI.
        let columns = (PANEL_WIDTH * window.scale_factor()) as usize;
        match self {
            Self::Line | Self::LineReference | Self::LineTooltip => assert_eq!(paths, CHARTS * line_paths),
            Self::HorizontalBar => assert!(quads >= count, "{quads} horizontal bars"),
            Self::WindowBar => assert!(quads >= CHARTS * 64),
            Self::Bar | Self::WideBar | Self::IdentityBar | Self::GradientBar if rows > columns => {
                // Adjacent dense bars can share a rectangle. Measure their
                // painted width, excluding the one-pixel horizontal grid.
                let width: f32 = scene
                    .quads
                    .iter()
                    .filter(|quad| quad.bounds.size.height.as_f32() > window.scale_factor())
                    .map(|quad| quad.bounds.size.width.as_f32())
                    .sum();
                assert!(width >= (CHARTS * columns / 2) as f32, "{width} device pixels of bars");
            }
            Self::Bar | Self::WideBar | Self::GradientBar | Self::IdentityBar => {
                assert!(quads >= count, "{quads} bar quads")
            }
            Self::Segmented => assert!(quads >= count, "{self:?}: {quads} quads"),
            Self::Candle if rows > columns => assert!(quads >= CHARTS * 2, "{quads} candle quads"),
            Self::Candle => assert!(quads >= count * 2, "{quads} candle quads"),
            Self::Area => assert!(paths >= CHARTS * 2, "{paths} area paths"),
            Self::Pie | Self::Donut => assert!(paths >= count, "{paths} slice paths"),
            Self::Radar => assert!(paths >= CHARTS * 2, "{paths} radar paths"),
            Self::Sankey | Self::SankeyLabels => {
                assert!(paths >= count / 5 * 4, "{paths} ribbons");
                assert!(quads >= count, "{quads} node quads");
            }
        }
    }

    pub(super) fn points(self, window: &Window, rows: usize) -> [Point<Pixels>; 2] {
        let columns = (PANEL_WIDTH * window.scale_factor()) as usize;
        if self == Self::Candle && rows > columns {
            // Adjacent wicks or bodies can share a quad. Check their total
            // width outside the timer. This page has no grid or backdrop.
            let width: f32 = window
                .rendered_scene()
                .quads
                .iter()
                .map(|q| q.bounds.size.width.as_f32())
                .sum();
            assert!(
                width >= (CHARTS * columns * 2) as f32,
                "{width} device pixels of candles"
            );
        }
        if matches!(
            self,
            Self::Bar | Self::WideBar | Self::GradientBar | Self::HorizontalBar | Self::Candle
        ) && rows <= 192
        {
            // GPUI can split a rounded rectangle into strips with identical
            // bounds. Count unique marks once, outside the timed mount.
            let marks: std::collections::HashSet<_> = window
                .rendered_scene()
                .quads
                .iter()
                .map(|quad| quad.bounds)
                .filter(|b| match self {
                    Self::HorizontalBar => b.size.height < b.size.width,
                    _ => b.size.width.as_f32() < PANEL_WIDTH * window.scale_factor() / 2.,
                })
                .map(|b| b.map(|v| v.as_f32() as i32))
                .collect();
            let per_row = if self == Self::Candle { 2 } else { 1 };
            assert_eq!(marks.len(), CHARTS * rows * per_row);
        }
        let at = |x, y| point(px(x), px(y));
        match self {
            Self::HorizontalBar => [at(101., 50.), at(101., 130.)],
            Self::Pie | Self::Donut => [at(109., 93.), at(251., 93.)],
            Self::Radar => [at(132., 100.), at(228., 100.)],
            Self::Segmented => [at(75., 8.), at(285., 8.)],
            Self::Sankey | Self::SankeyLabels => {
                // Label gutters differ. Locate the first panel's top and bottom
                // sources once, outside every measured interval.
                let sources = window
                    .rendered_scene()
                    .quads
                    .iter()
                    .map(|quad| quad.bounds.map(|v| px(v.as_f32() / window.scale_factor())))
                    .filter(|b| b.size.width == px(12.) && b.left() < px(100.) && b.top() < px(200.));
                let top = sources.clone().min_by_key(|b| b.top()).expect("top source").center();
                let bottom = sources.max_by_key(|b| b.top()).expect("bottom source").center();
                assert_ne!(top, bottom);
                [top, bottom]
            }
            _ => [at(101., 97.), at(255., 97.)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CASES, Candle, Kind, Series, candle};

    #[test]
    fn both_candle_trends_have_visible_bodies_and_wicks() {
        for (mid, rising) in [(50.25, true), (70.25, false)] {
            let Candle { open, high, low, close } = candle(mid);
            assert_eq!(close > open, rising);
            assert_ne!(open, close);
            assert!(low < open.min(close) && open.max(close) < high);
        }
    }

    #[test]
    fn sankey_cases_use_all_nodes_and_balance_each_merge() {
        for &(name, kind, count) in CASES {
            if !matches!(kind, Kind::Sankey | Kind::SankeyLabels) {
                continue;
            }
            let series = Series {
                id: 0,
                kind,
                rows: (0..count).map(|i| (format!("A{i}").into(), i as f64 + 0.5)).collect(),
                trace: Default::default(),
                build: |_| unreachable!(),
            };
            let mut totals = vec![(0., 0.); count];
            for link in series.links() {
                totals[link.source].1 += link.value;
                totals[link.target].0 += link.value;
            }
            for (incoming, outgoing) in totals {
                assert!(incoming + outgoing > 0., "unused node in {name}");
                if incoming > 0. && outgoing > 0. {
                    assert_eq!(incoming, outgoing, "unbalanced merge in {name}");
                }
            }
        }
    }
}
