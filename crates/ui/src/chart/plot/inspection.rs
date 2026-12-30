//! Cursor presentation outside the replayed GPUI scene. Retain the projected
//! samples, never the source history or element tree.
use super::*;
use crate::chart::parts::{Tooltip, paint_dot};
use treen_base::chart::ChartCursor;

pub(in crate::chart) struct Inspection {
    cursor: Entity<ChartCursor>,
    pub(super) timeline: Rc<Vec<(f64, usize)>>,
    points: Rc<[f32]>,
    pub(super) columns: Vec<Column>,
    along: Axis,
    reverse: bool,
    spacing: f32,
    plot: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    mask: ContentMask<Pixels>,
    time: bool,
    x_format: Option<Format>,
    total: Option<SharedString>,
    source: Option<Rc<precision::Source>>,
    total_format: Option<Format>,
    position: ChartTooltipPosition,
}
pub(super) struct Readout {
    pub(super) name: SharedString,
    pub(super) mark: Swatch,
    pub(super) format: Option<Format>,
    pub(super) included: bool,
    pub(super) origin: Option<ChartNumber>,
}
impl Readout {
    pub(super) fn append(
        &self,
        rows: &mut Vec<ChartTooltipRow>,
        total: &mut ChartNumber,
        value: f64,
        candle: Option<&Candle>,
        key: Option<(ElementId, Option<ElementId>)>,
    ) {
        if !value.is_finite() {
            return;
        }
        if self.included {
            *total = total.plus(ChartNumber::restore(self.origin, value));
        }
        let mut push = |name: SharedString, value: f64| {
            rows.push(ChartTooltipRow {
                point_id: key.as_ref().and_then(|k| k.1.clone()),
                series_id: key.as_ref().map(|k| k.0.clone()),
                name,
                value: ChartNumber::restore(self.origin, value).into_chart_value(),
                mark: Some(self.mark),
                formatted: self.format.as_deref().unwrap_or(&plain)(value),
                value_color: None,
            });
        };
        if let Some(c) = candle {
            for (k, v) in [
                ("chart.open", c.open),
                ("chart.high", c.high),
                ("chart.low", c.low),
                ("chart.close", c.close),
            ] {
                push(format!("{} {}", self.name, tr(k)).into(), v);
            }
        } else {
            push(self.name.clone(), value);
        }
    }
}
pub(super) struct Column {
    pub(super) indices: Vec<usize>,
    pub(super) samples: Vec<(f64, f64)>,
    pub(super) prices: Vec<Candle>,
    pub(super) tops: Vec<f64>,
    pub(super) info: Readout,
    pub(super) dot: Option<Hsla>,
    pub(super) axis: ValueAxis,
    pub(super) log: bool,
}
impl Column {
    fn at(&self, i: usize) -> Option<(f64, usize)> {
        let local = if self.indices.is_empty() {
            i
        } else {
            self.indices.binary_search(&i).ok()?
        };
        let y = self.samples.get(local)?.1;
        y.is_finite().then_some((y, local))
    }
}
pub(super) struct Placement {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) plot: Bounds<Pixels>,
    pub(super) position: ChartTooltipPosition,
    pub(super) along: Axis,
    pub(super) spacing: f32,
}
impl Placement {
    pub(super) fn place(&self, tooltip: Tooltip, center: Pixels, window: &mut Window, cx: &mut App) {
        let Self {
            plot,
            bounds,
            position,
            along,
            spacing,
        } = *self;
        let gap = cx.theme().space().s8;
        use ChartTooltipPosition::*;
        match (position, along) {
            (Above | Below, _) => {
                let x = if along == Axis::Horizontal {
                    center
                } else {
                    plot.center().x
                };
                place_tooltip(
                    tooltip,
                    TooltipAnchor::Above(x).position(position, bounds),
                    gap,
                    bounds,
                    window,
                    cx,
                );
            }
            (Beside | Left | Right, Axis::Vertical) => place_tooltip(
                tooltip,
                TooltipAnchor::Beside(point(plot.center().x, center)).position(position, plot),
                gap,
                plot,
                window,
                cx,
            ),
            (_, Axis::Horizontal) => place_tooltip(
                tooltip,
                TooltipAnchor::Beside(point(center, plot.top())).position(position, plot),
                gap + CURSOR_DOT_RADIUS,
                plot,
                window,
                cx,
            ),
            (_, Axis::Vertical) => {
                let half = plot.size.height * spacing / 2.;
                let row = Bounds::from_corners(point(plot.left(), center - half), point(plot.right(), center + half));
                place_tooltip(tooltip, TooltipAnchor::Above(plot.center().x), gap, row, window, cx);
            }
        }
    }
}
impl Inspection {
    pub(super) fn new(
        cursor: Entity<ChartCursor>,
        extra: &Extras,
        along: Axis,
        position: ChartTooltipPosition,
        total: Option<SharedString>,
        total_format: Option<Format>,
    ) -> Self {
        Self {
            cursor,
            along,
            reverse: extra.reverse,
            spacing: extra.coords.as_ref().unwrap().band,
            timeline: Rc::default(),
            points: extra.coords.as_ref().unwrap().points.clone(),
            columns: vec![],
            plot: Default::default(),
            bounds: Default::default(),
            mask: Default::default(),
            time: extra.time,
            x_format: extra.x_format.clone(),
            total,
            source: extra.source.clone(),
            total_format,
            position,
        }
    }
    pub(super) fn layout(&mut self, bounds: Bounds<Pixels>, plot: Bounds<Pixels>, window: &Window) {
        self.bounds = bounds;
        self.plot = plot;
        self.mask = window.content_mask();
    }
    pub(in crate::chart) fn active(&self, cx: &App) -> Option<(usize, Pixels)> {
        let i = self.cursor.read(cx).visible(false)?;
        Some((
            i,
            self.plot.origin.along(self.along) + self.plot.size.along(self.along) * *self.points.get(i)?,
        ))
    }
    pub(in crate::chart) fn prepaint(&self, window: &mut Window, cx: &mut App) {
        let Some((i, center)) = self.active(cx) else { return };
        let mut total = ChartNumber::Float(0.);
        let mut rows = Vec::with_capacity(self.columns.len() + usize::from(self.total.is_some()));
        for column in &self.columns {
            if let Some((y, k)) = column.at(i) {
                column.info.append(&mut rows, &mut total, y, column.prices.get(k), None);
            }
        }
        if rows.is_empty() {
            return;
        }
        if let Some(name) = &self.total
            && total.into_chart_value().is_finite()
        {
            rows.push(ChartTooltipRow {
                name: name.clone(),
                value: total.into_chart_value(),
                mark: None,
                formatted: self.source.as_ref().map_or_else(
                    || self.total_format.as_deref().unwrap_or(&plain)(total.into_chart_value()),
                    |s| s.format(total),
                ),
                point_id: None,
                series_id: None,
                value_color: None,
            });
        }
        let x = self.timeline[i].0;
        let label = if let Some(f) = &self.x_format {
            f(x)
        } else if self.time {
            scales::time_label(x)
        } else {
            plain(x)
        };
        Placement {
            bounds: self.bounds,
            plot: self.plot,
            along: self.along,
            position: self.position,
            spacing: self.spacing,
        }
        .place(Tooltip::Rows(Some(label), rows), center, window, cx);
    }
    pub(in crate::chart) fn paint(&self, window: &mut Window, cx: &App) {
        let Some((i, x)) = self.active(cx) else { return };
        let plot = self.plot;
        window.with_content_mask(Some(self.mask), |window| {
            window.paint_quad(fill(
                Bounds::new(
                    plot.origin.apply_along(self.along, |_| x.floor()),
                    plot.size.apply_along(self.along, |_| px(1.)),
                ),
                cx.theme().border,
            ));
            window.with_content_mask(Some(ContentMask { bounds: plot }), |window| {
                for column in &self.columns {
                    let Some(color) = column.dot else { continue };
                    let Some((value, _)) = column.at(i) else { continue };
                    let value = column.tops.get(i).copied().unwrap_or(value);
                    let axis = column.axis;
                    if !(axis.min..=axis.max).contains(&value) {
                        continue;
                    }
                    let t = if column.log {
                        ((value.ln() - axis.min.ln()) / (axis.max.ln() - axis.min.ln())) as f32
                    } else {
                        axis.fraction(value)
                    };
                    let t = if self.reverse { 1. - t } else { t };
                    let p = match self.along {
                        Axis::Horizontal => point(x, plot.bottom() - plot.size.height * t),
                        Axis::Vertical => point(plot.left() + plot.size.width * t, x),
                    };
                    paint_dot(p, CURSOR_DOT_RADIUS, color, Some(cx.theme().background), window);
                }
            });
        });
    }
}
