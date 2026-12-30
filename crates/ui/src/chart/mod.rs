//! Charts over rows of the host's own type. Closures read a label and the values from each
//! row once, when the chart is built. Series take the theme's chart palette in order.
//! Owned rows and borrowed slices both work. Converting to an element drops the source rows.
//! Use `.row_id(...)` to follow rows through reordering or a locale change. By default,
//! keyboard selection follows the label, or the row position for an empty label.
//! The pointer and the arrow keys move one cursor that shows the values.
//! On a dashboard, keep one [`ChartView`] per panel to reuse unchanged charts.
//! Opt into an entrance with `.appear(true)`. It runs once per mounted chart ID.

mod common;
mod data;
pub use data::ChartData;
pub use treen_base::chart::{ChartAction, ChartViewport, SankeyAlign, SankeyValueScale};
mod primitives;
pub use primitives::{ChartAxis, ChartPath};
#[cfg(feature = "decimal")]
pub use treen_base::chart::Decimal;
pub use treen_base::chart::{BandScale, ChartScale, LinearScale, OrdinalScale, PointScale, ScaleValue};
#[cfg(feature = "decimal")]
impl ChartValue for Decimal {
    fn into_chart_value(self) -> f64 {
        self.try_into().unwrap_or(f64::NAN)
    }
    fn into_chart_number(self) -> ChartNumber {
        ChartNumber::Decimal(self)
    }
}
pub use element::{ChartHitTest, Plot as PlotRenderer, PlotView};
pub use parts::{PathCache, PathScope};
pub use plot::Curve as ChartCurve;
mod fill;
mod flow;
pub use flow::SankeyLabel;
mod legend;
mod parts;
mod precision;
pub use precision::ChartNumber;
mod pie;

mod radar;
mod segments;
mod slices;
#[cfg(test)]
mod tests;
mod update;
mod view;

use std::rc::Rc;

use gpui::*;

pub use common::ChartStatus;
pub use fill::{ChartFill, ChartStroke};
use flow::{Flow, Link};
pub use legend::{ChartLegendChange, ChartLegendItem};
pub use parts::{ChartTooltip, ChartTooltipRow};
use plot::{AxisOptions, Candles, Curve, Input, Kind, SeriesSet};
pub use plot::{ChartLayer, ChartLayerError, ChartPoint, LayerChart, Plot, Scale, Shape};
use radar::Radar;
use slices::{Slices, Track};
pub use view::ChartView;

/// Time on a continuous axis, expressed in Unix milliseconds.
pub trait ChartTime {
    /// Convert a date or instant to the common UTC timeline.
    fn unix_millis(self) -> i64;
}

impl ChartTime for i64 {
    fn unix_millis(self) -> i64 {
        self
    }
}

impl ChartTime for chrono::NaiveDate {
    fn unix_millis(self) -> i64 {
        self.and_time(chrono::NaiveTime::MIN).and_utc().timestamp_millis()
    }
}

impl ChartTime for chrono::NaiveDateTime {
    fn unix_millis(self) -> i64 {
        self.and_utc().timestamp_millis()
    }
}

impl<Tz: chrono::TimeZone> ChartTime for chrono::DateTime<Tz> {
    fn unix_millis(self) -> i64 {
        self.timestamp_millis()
    }
}

impl<T: ChartTime + Clone> ChartTime for &T {
    fn unix_millis(self) -> i64 {
        (*self).clone().unix_millis()
    }
}

/// Name and optional visual overrides shared by Cartesian series and overlays.
#[derive(Clone)]
pub struct ChartSeries {
    id: Option<Box<ElementId>>,
    name: SharedString,
    fill: Option<ChartFill>,
    stroke: Option<ChartStroke>,
}

impl ChartSeries {
    /// Use the next theme color.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            name: name.into(),
            fill: None,
            stroke: None,
        }
    }
    /// Keep legend state and update transitions attached to this series when its name or position changes.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(Box::new(id.into()));
        self
    }

    /// Set the mark's fill and legend swatch.
    pub fn fill(mut self, fill: impl Into<ChartFill>) -> Self {
        self.fill = Some(fill.into());
        self
    }
    /// Set a bar outline or a line's color, width and dash lengths.
    pub fn stroke(mut self, stroke: ChartStroke) -> Self {
        self.stroke = Some(stroke);
        self
    }
}

impl From<&'static str> for ChartSeries {
    fn from(name: &'static str) -> Self {
        Self::new(name)
    }
}

impl From<SharedString> for ChartSeries {
    fn from(name: SharedString) -> Self {
        Self::new(name)
    }
}

/// A number read from chart data or used as a scale limit.
///
/// Cartesian rows keep wide integers and decimals until linear projection.
/// Use typed domain endpoints to distinguish close readings far from zero.
/// Stacks, logarithmic scales and unshifted coordinates use `f64`. Shared
/// streams can set fixed origins with [`ChartData::relative`].
pub trait ChartValue {
    /// Return the numeric value used for layout, formatting and hit testing.
    fn into_chart_value(self) -> f64;

    /// Preserve a wide input until an axis can subtract its origin. Existing
    /// implementors that only provide a floating point value need no changes.
    fn into_chart_number(self) -> ChartNumber
    where
        Self: Sized,
    {
        ChartNumber::Float(self.into_chart_value())
    }
}

macro_rules! chart_values {
    ($($ty:ty),*) => {$(
        impl ChartValue for $ty {
            fn into_chart_value(self) -> f64 {
                self as f64
            }
        }
    )*};
}

chart_values!(f32, f64, i8, i16, i32, u8, u16, u32);

macro_rules! wide_values {
    ($kind:ident, $($ty:ty),*) => {$(
        impl ChartValue for $ty {
            fn into_chart_value(self) -> f64 { self as f64 }
            fn into_chart_number(self) -> ChartNumber {
                ChartNumber::$kind(self as _)
            }
        }
    )*};
}

wide_values!(Signed, i64, i128, isize);
wide_values!(Unsigned, u64, u128, usize);

impl<V: ChartValue> ChartValue for Option<V> {
    fn into_chart_value(self) -> f64 {
        self.map_or(f64::NAN, ChartValue::into_chart_value)
    }
    fn into_chart_number(self) -> ChartNumber {
        self.map_or(ChartNumber::Float(f64::NAN), ChartValue::into_chart_number)
    }
}

impl<V: ChartValue + Copy> ChartValue for &V {
    fn into_chart_value(self) -> f64 {
        (*self).into_chart_value()
    }
    fn into_chart_number(self) -> ChartNumber {
        (*self).into_chart_number()
    }
}

/// Shared capacity for a group of segmented bars. Calculate once per data update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SegmentScale(f64);

impl SegmentScale {
    /// Largest finite positive row total, ignoring invalid or empty rows.
    pub fn from_totals<V: ChartValue>(totals: impl IntoIterator<Item = V>) -> Self {
        totals.into_iter().fold(Self::default(), Self::include)
    }

    /// Largest sum of positive, finite parts across the rows.
    pub fn from_rows<V: ChartValue>(rows: impl IntoIterator<Item = impl IntoIterator<Item = V>>) -> Self {
        Self::from_totals(rows.into_iter().map(|row| {
            row.into_iter()
                .map(ChartValue::into_chart_value)
                .filter(|v| v.is_finite() && *v > 0.)
                .sum::<f64>()
        }))
    }

    /// Expand the scale to accommodate a target or a minimum capacity.
    pub fn include(self, value: impl ChartValue) -> Self {
        let value = value.into_chart_value();
        if value.is_finite() {
            Self(self.0.max(value))
        } else {
            self
        }
    }

    /// Return the common upper bound.
    pub fn capacity(self) -> f64 {
        self.0
    }
}

impl ChartValue for SegmentScale {
    fn into_chart_value(self) -> f64 {
        self.0
    }
}

fn nonnegative(length: Pixels) -> Pixels {
    if f32::from(length).is_finite() {
        length.max(px(0.))
    } else {
        px(0.)
    }
}

fn read_values<T, V: ChartValue>(rows: &[T], read: impl Fn(&T) -> V) -> Vec<f64> {
    rows.iter().map(|row| read(row).into_chart_value()).collect()
}

// Accessors run eagerly. Keep only the projected columns in GPUI's 'static view,
// so a host can lend its rows for the duration of the builder chain.
macro_rules! chart_element {
    ($name:ident, $($field:ident),+) => {
        impl<T> IntoElement for $name<T> {
            type Element = ViewElement<$name<()>>;

            #[track_caller]
            fn into_element(self) -> Self::Element {
                ViewElement::new($name {
                    data: Vec::new(),
                    $($field: self.$field,)+
                })
            }
        }
    };
}

macro_rules! selection_options {
    ($field:ident) => {
        /// Set whether Tab visits the plot. Pointer interaction remains enabled.
        /// Use this in a grid that already provides keyboard access to each row.
        pub fn tab_stop(mut self, enabled: bool) -> Self {
            self.$field.interaction.tab_stop = enabled;
            self
        }

        /// Display a host-controlled source row. Pass None to display no selection.
        pub fn selected(mut self, index: Option<usize>) -> Self {
            let options = self.$field.options.edit();
            options.mark = None;
            options.selected = Some(index);
            options.selected_id = None;
            self
        }

        /// Control selection by stable row ID. An absent ID clears the selection.
        pub fn selected_id(mut self, id: impl Into<ElementId>) -> Self {
            let options = self.$field.options.edit();
            options.mark = None;
            options.selected = Some(None);
            options.selected_id = Some(id.into());
            self
        }

        /// Observe pointer and keyboard selection changes, including dismissal.
        /// The index refers to the source data (node order for Sankey). This is separate from activation.
        pub fn on_selection_change(
            mut self,
            listener: impl Fn(&Option<ChartActivation>, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.$field.options.edit().changed = Some(Box::new(listener));
            self
        }
    };
}

macro_rules! chart_options {
    ($field:ident, $format_doc:literal, $interaction_doc:literal $(,)?) => {
        /// Set the chart status. Auto supplies a translated placeholder for empty data.
        pub fn status(mut self, status: ChartStatus) -> Self {
            self.$field.options.edit().status = Some(status);
            self
        }

        /// Interpolate changes using theme motion. A visible cursor always reads current data.
        /// Disabled by default and on static charts.
        pub fn animate_changes(mut self, enabled: bool) -> Self {
            self.$field.options.edit().animate = enabled;
            self
        }

        selection_options!($field);

        /// Choose where the tooltip opens.
        pub fn tooltip_position(mut self, position: ChartTooltipPosition) -> Self {
            self.$field.tooltip_position = position;
            self
        }

        /// Name the chart for assistive technology.
        pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
            self.$field.name = Some(label.into());
            self
        }

        #[doc = $format_doc]
        pub fn value_format<S: Into<SharedString>>(mut self, format: impl Fn(f64) -> S + 'static) -> Self {
            self.$field.format = Some(Rc::new(move |value| format(value).into()));
            self
        }

        /// Replace the contents of the tooltip with a GPUI element. Only called for an
        /// active item with visible values. Positioning and the accessible description
        /// stay with the chart, including when navigating by keyboard.
        pub fn tooltip_content<E: IntoElement>(
            mut self,
            content: impl FnOnce(ChartTooltip<'_>, &mut Window, &mut App) -> E + 'static,
        ) -> Self {
            self.$field.tooltip = Some(Box::new(move |tip, window, cx| {
                content(tip, window, cx).into_any_element()
            }));
            self
        }

        #[doc = $interaction_doc]
        pub fn interactive(mut self, interactive: bool) -> Self {
            self.$field.interaction.enabled = interactive;
            self
        }

        /// Customize the default tooltip's text and value color for the active source row.
        /// The callback only runs for visible entries. The formatted text is also read aloud.
        pub fn tooltip_value(mut self, edit: impl Fn(usize, &mut $crate::chart::ChartTooltipRow) + 'static) -> Self {
            self.$field.options.edit().tooltip_value = Some(Box::new(edit));
            self
        }

        /// Replay the entrance whenever this key changes, keeping navigation and legend state.
        pub fn appear_key(mut self, key: impl Into<ElementId>) -> Self {
            self.$field.options.edit().appear_key = Some(key.into());
            self.$field.appear = true;
            self
        }

        /// Animate the marks when the chart first appears. Off by default.
        /// Data changes keep the same entrance. Selecting a datum or enabling
        /// reduced motion immediately shows the complete chart.
        pub fn appear(mut self, enabled: bool) -> Self {
            self.$field.appear = enabled;
            self
        }
    };
}

/// A row activated by click, Enter or Space. Hover and arrow navigation only move the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartActivation {
    /// Original zero-based row, before removal of empty slices.
    pub index: usize,
    /// Stable ID supplied by `.row_id(...)`, when present.
    pub row_id: Option<ElementId>,
    /// Zero-based series for a click on an individual bar or scatter point. Keyboard activation selects a category.
    pub series: Option<usize>,
    /// Explicit stable series ID of the activated mark, when supplied.
    pub series_id: Option<ElementId>,
}

type Activate = Box<dyn Fn(&ChartActivation, &mut Window, &mut App)>;

macro_rules! activation {
    ($field:ident) => {
        /// Activate the clicked item or the current keyboard category. Ignored on static charts.
        pub fn on_activate(mut self, handler: impl Fn(&ChartActivation, &mut Window, &mut App) + 'static) -> Self {
            self.$field.activate = Some(Box::new(handler));
            self
        }
    };
}

/// Preferred position of a chart's tooltip.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ChartTooltipPosition {
    /// Beside vertical columns and above horizontal bars.
    #[default]
    Auto,
    /// Outside the chart, falling back below it when there is insufficient space above.
    Above,
    /// Next to the selected category, flipping at the edge of the window.
    Beside,
    /// Below the chart, flipping above when there is insufficient space.
    Below,
    /// Prefer the left side of the selected item.
    Left,
    /// Prefer the right side of the selected item.
    Right,
}

macro_rules! axes {
    () => {
        /// Link the x range, cursor and brush with other charts. Categories use their source indices.
        pub fn viewport(mut self, view: &ChartViewport) -> Self {
            self.plot.extra().link = Some(Box::new(plot::Link::new(view.clone())));
            self
        }
        /// Limit a continuous axis to this inclusive interval. Time bounds use Unix milliseconds.
        pub fn x_domain(mut self, min: impl ChartValue, max: impl ChartValue) -> Self {
            self.plot.set_domain(crate::chart::plot::Input::XDomain, min, max);
            self
        }

        /// Format continuous coordinates when no row labels were supplied.
        pub fn x_tick_format<S: Into<SharedString>>(mut self, format: impl Fn(f64) -> S + 'static) -> Self {
            self.plot.extra().x_format = Some(Rc::new(move |v| format(v).into()));
            self
        }

        /// Control a row and series together. Stable IDs take precedence over indices.
        /// Pass an event from `on_selection_change` or `on_activate` to restore its mark.
        pub fn selected_mark(mut self, mark: Option<ChartActivation>) -> Self {
            let options = self.plot.options.edit();
            options.selected = Some(mark.as_ref().map(|m| m.index));
            options.selected_id = mark.as_ref().and_then(|m| m.row_id.clone());
            options.mark = mark.map(|m| {
                Box::new(crate::chart::common::Mark {
                    selected: m.series,
                    id: m.series_id,
                    ..Default::default()
                })
            });
            self
        }

        /// Name the category or continuous axis.
        pub fn x_axis_title(mut self, title: impl Into<SharedString>) -> Self {
            self.plot.extra().x_title = Some(title.into());
            self
        }

        /// Name the primary value axis.
        pub fn y_axis_title(mut self, title: impl Into<SharedString>) -> Self {
            self.plot.extra().y_title = Some(title.into());
            self
        }

        /// Show a unit once in the primary axis heading.
        pub fn y_unit(mut self, unit: impl Into<SharedString>) -> Self {
            self.plot.extra().unit = Some(unit.into());
            self
        }

        /// Use a base-ten value scale. Non-positive samples become gaps.
        pub fn y_log(mut self, enabled: bool) -> Self {
            self.plot.extra().log = enabled;
            self
        }

        /// Format primary values and ticks in source units. On a translated linear
        /// axis this receives a reconstructed integer or decimal. Untranslated
        /// coordinates are `ChartNumber::Float`. A later `value_format` overrides it.
        pub fn number_format<S: Into<SharedString>>(
            mut self,
            format: impl Fn(crate::ChartNumber) -> S + 'static,
        ) -> Self {
            self.plot.number_format(move |v| format(v).into());
            self
        }

        /// Override the numeric format on the axis only. Defaults to the value formatter.
        pub fn y_tick_format<S: Into<SharedString>>(mut self, format: impl Fn(f64) -> S + 'static) -> Self {
            self.plot.tick_format = Some(Rc::new(move |value| format(value).into()));
            self
        }

        /// Request evenly spaced labels, including both ends for counts of two or more.
        /// A count of one requests the last category. Zero hides all category ticks.
        pub fn x_tick_count(mut self, count: usize) -> Self {
            self.plot.x_ticks = Some(plot::TickSelection::Count(count));
            self
        }

        /// Reserve space for the final category even when automatic thinning would skip it.
        pub fn x_keep_last(mut self, keep: bool) -> Self {
            self.plot.keep_last = keep;
            self
        }

        /// Fix both ends of the value axis. Automatic ranges include zero except for candlesticks.
        pub fn y_domain(mut self, min: impl ChartValue, max: impl ChartValue) -> Self {
            self.plot.set_domain(crate::chart::plot::Input::YDomain, min, max);
            self
        }

        /// Aim for this many intervals on the value axis (1 to 1000, default 4).
        pub fn y_ticks(mut self, count: usize) -> Self {
            self.plot.ticks = count.max(1);
            self.plot.forget(crate::chart::plot::Input::Ticks);
            self.plot.tick_values = None;
            self.plot.tick_step = None;
            self
        }

        /// Space ticks by this amount, starting at the lower domain bound.
        /// Automatic bounds expand to multiples of the step. Invalid or excessive steps use automatic ticks.
        pub fn y_tick_step(mut self, step: impl ChartValue) -> Self {
            self.plot.tick_step = Some(step.into_chart_value());
            self.plot.forget(crate::chart::plot::Input::Ticks);
            self.plot.tick_values = None;
            self
        }

        /// Choose exact ticks and grid lines. Without a domain, two or more distinct
        /// ticks define its bounds. Keeps at most 1001 finite tick values.
        pub fn y_tick_values<V: ChartValue>(mut self, values: impl IntoIterator<Item = V>) -> Self {
            self.plot.set_ticks(values);
            self.plot.tick_step = None;
            self
        }

        /// Draw a dashed rule at a value without changing the axis range.
        /// Call again for another rule. Non-finite and out-of-range values are skipped.
        pub fn reference_line(mut self, value: impl ChartValue) -> Self {
            let value = self.plot.scalar(
                crate::chart::plot::Input::Reference(self.plot.references.len()),
                value,
            );
            if value.is_finite() {
                self.plot.references.push(value);
            }
            self
        }

        /// Show grid lines at the value ticks. Enabled by default.
        pub fn grid(mut self, grid: bool) -> Self {
            self.plot.grid = grid;
            self
        }

        /// Add evenly spaced grid columns. Zero disables them.
        pub fn grid_columns(mut self, count: usize) -> Self {
            self.plot.extra().grid_columns = count.min(1000);
            self
        }
        /// Draw dashed grid lines on both axes.
        pub fn grid_dashed(mut self, dashed: bool) -> Self {
            self.plot.extra().grid_dashed = dashed;
            self
        }
        /// Draw value tick labels inside the plotting area.
        pub fn y_axis_inside(mut self, inside: bool) -> Self {
            self.plot.extra().inside = inside;
            self
        }
        /// Extra logical pixels beyond the high and low ends of the value axis.
        pub fn y_padding(mut self, high: impl Into<Pixels>, low: impl Into<Pixels>) -> Self {
            self.plot.extra().padding = (nonnegative(high.into()), nonnegative(low.into()));
            self
        }

        /// Show category labels, on the left for horizontal bars. Enabled by default.
        pub fn x_axis(mut self, shown: bool) -> Self {
            self.plot.x_axis = shown;
            self
        }

        /// Show value labels, below the plot for horizontal bars. Enabled by default.
        pub fn y_axis(mut self, shown: bool) -> Self {
            self.plot.y_axis = shown;
            self
        }

        chart_options!(
            plot,
            "Format values on the axis, in the tooltip and for assistive technology.",
            "Let the pointer and the arrow keys show the values of a category. Enabled by default.",
        );
    };
}

macro_rules! tooltip_by_row {
    () => {
        tooltip_by_row!(|_: &Self| 0usize);
    };
    ($start:expr) => {
        /// Extract only the row context needed for styling tooltip values.
        /// The chart releases borrowed input rows before paint. The editor runs
        /// only for active values and follows source rows across sorting and filtering.
        pub fn tooltip_value_by_row<C: 'static>(
            self,
            read: impl Fn(&T) -> C,
            edit: impl Fn(&C, &mut ChartTooltipRow) + 'static,
        ) -> Self {
            let start = ($start)(&self);
            let context: Vec<_> = self.data.iter().map(read).collect();
            self.tooltip_value(move |i, row| {
                if let Some(value) = i.checked_sub(start).and_then(|i| context.get(i)) {
                    edit(value, row);
                }
            })
        }
    };
}

macro_rules! auto_id {
    () => {
        /// Use the caller's file, line and column as the chart ID. For reorderable
        /// lists use an explicit ID or a keyed GPUI parent per row.
        #[track_caller]
        pub fn auto(data: impl IntoIterator<Item = T>) -> Self {
            Self::new(std::panic::Location::caller(), data)
        }
    };
}

macro_rules! chart {
    ($(#[$doc:meta])* $name:ident, $marks:ty, $new:expr) => {
        $(#[$doc])*
        #[must_use]
        pub struct $name<T> {
            data: Vec<T>,
            plot: AxisOptions,
            marks: $marks,
        }

        impl<'a, T> $name<&'a T> {
            /// Build only the visible part of a slice sorted by finite, nondecreasing x.
            /// Both limits are inclusive. The coordinate accessor must be deterministic.
            /// Up to two neighbors per side are read for line continuity. Events and
            /// controlled selection retain indices into the full slice.
            /// For a linked chart pass `view.range(cx)` and chain `.viewport(&view)`.
            pub fn new_visible<V: ChartValue>(
                id: impl Into<ElementId>,
                data: &'a [T],
                range: (impl ChartValue, impl ChartValue),
                x: impl Fn(&T) -> V,
            ) -> Self {
                let (lo, hi) = (range.0.into_chart_number(), range.1.into_chart_number());
                let (start, end) = if hi.offset(lo) > 0. && hi.into_chart_value().is_finite() && lo.into_chart_value().is_finite() {
                    let first = data.partition_point(|r| x(r).into_chart_number().offset(lo) < 0.);
                    let end = data.partition_point(|r| x(r).into_chart_number().offset(hi) <= 0.);
                    (first.saturating_sub(2), end.saturating_add(2).min(data.len()))
                } else {
                    (0, data.len())
                };
                let mut chart = Self::new(id, &data[start..end]).x_value(|r| x(r)).x_domain(lo, hi);
                chart.plot.extra().source_start = start;
                chart
            }
        }

        impl<T> $name<T> {
            auto_id!();
            tooltip_by_row!(|s: &Self| s.plot.source_start());
            /// Plot one category per row, in the order given.
            pub fn new(id: impl Into<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
                Self::build(Some(id.into()), data)
            }

            fn build(id: Option<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
                let data: Vec<T> = data.into_iter().collect();
                Self {
                    plot: AxisOptions::new(id, data.len()),
                    marks: ($new)(data.len()),
                    data,
                }
            }

            /// Give each row a stable, unique ID for keyboard navigation across data changes.
            pub fn row_id<K: Into<ElementId>>(mut self, id: impl Fn(&T) -> K) -> Self {
                self.plot.row_ids = self.data.iter().map(|row| id(row).into()).collect();
                self
            }

            /// Reserve at least this many equally spaced slots on a discrete axis.
            /// Unused trailing slots are blank and never become navigation targets.
            /// Continuous axes and linked viewports use their own domain instead.
            pub fn category_count(mut self, count: usize) -> Self {
                self.plot.extra().category_count = count;
                self
            }

            /// Use a continuous numeric axis. Invalid coordinates are omitted.
            /// Sort by coordinate for drawing and navigation, preserving source indices in events.
            pub fn x_value<V: ChartValue>(mut self, read: impl Fn(&T) -> V) -> Self {
                self.plot.extra().x = Some(self.plot.column(Input::X, self.data.iter().map(read)));
                self.plot.extra().time = false;
                self
            }

            /// Use elapsed time between dates or instants. Default labels use UTC.
            pub fn x_time<V: ChartTime>(mut self, read: impl Fn(&T) -> V) -> Self {
                self.plot.forget(Input::X);
                self.plot.extra().x = Some(self.data.iter().map(|row| read(row).unix_millis() as f64).collect());
                self.plot.extra().time = true;
                self
            }

            /// Read the category label shown on the axis and in the tooltip.
            pub fn label<L: Into<SharedString>>(mut self, label: impl Fn(&T) -> L) -> Self {
                self.plot.labels = self.data.iter().map(|row| label(row).into()).collect();
                self
            }

            activation!(plot);
            axes!();

            /// Read the full category name for the tooltip and screen reader, independently of the axis label.
            pub fn tooltip_title<L: Into<SharedString>>(mut self, title: impl Fn(&T) -> L) -> Self {
                self.plot.titles = self.data.iter().map(|row| title(row).into()).collect();
                self
            }

            /// Limit labels to these source row indices. Out-of-range and duplicate entries are ignored.
            pub fn x_tick_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
                let start = self.plot.source_start();
                let mut indices: Vec<_> = indices.into_iter()
                    .filter_map(|i| i.checked_sub(start))
                    .filter(|&i| i < self.data.len()).collect();
                indices.sort_unstable();
                indices.dedup();
                self.plot.x_ticks = Some(plot::TickSelection::Indices(indices));
                self
            }

        }

        chart_element!($name, plot, marks);

        impl<T> Styled for $name<T> {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.plot.style
            }
        }

        impl<T: 'static> RenderOnce for $name<T> {
            fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
                self.marks.render(self.plot, window, cx)
            }
        }
    };
}

/// Placement of a chart's built-in legend.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ChartLegendPosition {
    /// Below the plot.
    #[default]
    Bottom,
    /// Above the plot.
    Top,
    /// In a column to the right of the plot.
    Right,
}

macro_rules! legend_options {
    ($field:ident) => {
        /// Toggle each legend entry with a click, Space or Enter on a keyed chart.
        pub fn interactive_legend(mut self, enabled: bool) -> Self {
            self.$field.controls.edit().interactive = enabled;
            self.legend(true)
        }

        /// Supply the set of hidden legend indices. The host accepts changes through on_legend_change.
        pub fn hidden_series(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
            let settings = self.$field.controls.edit();
            settings.hidden_ids = None;
            settings.hidden = Some(indices.into_iter().collect());
            self.legend(true)
        }

        /// Control visibility with stable series IDs, including row IDs on slices.
        pub fn hidden_series_ids<K: Into<ElementId>>(mut self, ids: impl IntoIterator<Item = K>) -> Self {
            let settings = self.$field.controls.edit();
            settings.hidden = None;
            settings.hidden_ids = Some(ids.into_iter().map(Into::into).collect());
            self.legend(true)
        }

        /// Observe legend visibility changes. Enables the interactive legend.
        pub fn on_legend_change(
            mut self,
            listener: impl Fn(&ChartLegendChange, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.$field.controls.edit().changed = Some(Rc::new(listener));
            self.interactive_legend(true)
        }

        /// Receive the stable ID and requested visibility of a toggled legend item.
        pub fn on_legend_toggle(
            mut self,
            listener: impl Fn(&ElementId, bool, &mut Window, &mut App) + 'static,
        ) -> Self {
            self.$field.controls.edit().toggle = Some(Rc::new(listener));
            self.interactive_legend(true)
        }

        /// Render the contents of each key. The chart retains any toggle behavior.
        pub fn legend_content<E: IntoElement>(
            mut self,
            render: impl Fn(&ChartLegendItem, &mut Window, &mut App) -> E + 'static,
        ) -> Self {
            self.$field.controls.edit().item = Some(Box::new(move |item, w, cx| {
                render(item, w, cx).into_any_element()
            }));
            self.legend(true)
        }

        /// Reserve a fixed height for aligned top or bottom legends. Excess rows are clipped.
        pub fn legend_height(mut self, height: impl Into<Pixels>) -> Self {
            self.$field.controls.edit().height = Some(nonnegative(height.into()));
            self.legend(true)
        }

        /// Show the legend in a particular position. A later `.legend(false)` hides it.
        pub fn legend_position(mut self, position: ChartLegendPosition) -> Self {
            self.$field.legend_layout.position = position;
            self.legend(true)
        }

        /// Show the legend and align entries along the row or column.
        pub fn legend_align(mut self, alignment: JustifyContent) -> Self {
            self.$field.legend_layout.align = Some(alignment);
            self.legend(true)
        }
    };
}

macro_rules! series {
    ($name:ident, $field:ident) => {
        impl<T> $name<T> {
            /// Add a series in the next color of the theme's chart palette.
            /// A value that is not finite leaves a gap.
            pub fn series<V: ChartValue>(self, name: impl Into<SharedString>, value: impl Fn(&T) -> V) -> Self {
                self.push(name.into(), None, value)
            }

            /// Add a series in a color of the host's choice.
            pub fn series_with_color<V: ChartValue>(
                self,
                name: impl Into<SharedString>,
                color: impl Into<Hsla>,
                value: impl Fn(&T) -> V,
            ) -> Self {
                self.push(name.into(), Some(color.into()), value)
            }

            fn push<V: ChartValue>(mut self, name: SharedString, color: Option<Hsla>, value: impl Fn(&T) -> V) -> Self {
                let values = self.series_values(value);
                self.$field.push(name, color, values);
                self
            }

            /// Add a series with an explicit fill.
            pub fn series_with_fill<V: ChartValue>(
                self,
                name: impl Into<SharedString>,
                fill: impl Into<ChartFill>,
                value: impl Fn(&T) -> V,
            ) -> Self {
                self.series_with_style(ChartSeries::new(name).fill(fill), value)
            }

            /// Set the fill and stroke together.
            pub fn series_with_style<V: ChartValue>(mut self, series: ChartSeries, value: impl Fn(&T) -> V) -> Self {
                let values = self.series_values(value);
                self.$field.styled(series, values);
                self
            }

            legend_options!($field);

            /// Show or hide the legend. Automatic legends start at two entries.
            /// Bar charts omit an automatic legend if it would crowd out the plot.
            pub fn legend(mut self, shown: bool) -> Self {
                self.$field.legend = Some(shown);
                self
            }
        }
    };
}

chart! {
    /// Grouped or stacked bars. Use `.horizontal()` for horizontal bars. The chart fills its parent's width
    /// and is 240 px tall. Use `.h(...)` or `.w(...)` to change that.
    /// The automatic legend and its gap may take up to half the chart height.
    /// Use `.legend(true)` to show all entries regardless of height.
    /// Below one device pixel per category, a single unstacked series with a
    /// uniform fill and no targets shows the range from the baseline to both
    /// extremes in each pixel column. Grouped bars drop the gaps first, then
    /// combine neighboring categories when each bar would be narrower than
    /// one device pixel. Each series keeps both extremes and their fills.
    /// The cursor still selects individual rows.
    ///
    /// ```
    /// use gpui::IntoElement;
    /// use treen_ui::BarChart;
    ///
    /// fn visits(months: &[(&'static str, usize, u64)]) -> impl IntoElement {
    ///     BarChart::new("visits", months)
    ///         .accessibility_label("Visits")
    ///         .label(|m| m.0)
    ///         .series("Desktop", |m| m.1)
    ///         .series("Mobile", |m| m.2)
    /// }
    /// ```
    BarChart, SeriesSet, |_| SeriesSet::new(Kind::Bar)
}

chart! {
    /// Independent points with a common numeric, time or category coordinate.
    /// The pointer selects the nearest marker, including when two rows share an x value.
    ScatterChart, SeriesSet, |_| SeriesSet::new(Kind::Scatter)
}

chart! {
    /// One line per series. Lines are smooth by default and never overshoot their points.
    /// The chart fills its parent's width and is 240 px tall.
    LineChart, SeriesSet, |_| SeriesSet::new(Kind::Line)
}

chart! {
    /// Filled areas under a line per series, overlapping or stacked.
    /// The chart fills its parent's width and is 240 px tall.
    AreaChart, SeriesSet, |_| SeriesSet::new(Kind::Area)
}

chart! {
    /// Open, high, low and close prices per category. A candle takes the theme's success
    /// color when the close is above the open and its destructive color when it is below.
    /// Incomplete candles are skipped and do not contribute to the price range.
    /// Below one device pixel per category, each column shows the first open,
    /// highest high, lowest low and last close of its complete candles.
    /// The cursor still selects individual rows.
    /// The value axis fits the prices instead of starting at zero. The chart fills its parent's width and is 240 px tall.
    CandlestickChart, Candles, Candles::new
}

macro_rules! tooltip_total {
    ($chart:ident) => {
        impl<T> $chart<T> {
            /// Append the sum of the active category's finite series values, excluding targets.
            pub fn tooltip_total(mut self, name: impl Into<SharedString>) -> Self {
                self.plot.total = Some((name.into(), None));
                self
            }

            /// Append a total supplied by each source row, e.g. when series overlap.
            pub fn tooltip_total_by<V: ChartValue>(
                mut self,
                name: impl Into<SharedString>,
                read: impl Fn(&T) -> V,
            ) -> Self {
                self.plot.total = Some((
                    name.into(),
                    Some(self.plot.column(Input::Total, self.data.iter().map(read))),
                ));
                self
            }
        }
    };
}

macro_rules! secondary_axis {
    () => {
        /// Set the independent value axis limits.
        pub fn secondary_domain(mut self, min: impl ChartValue, max: impl ChartValue) -> Self {
            self.plot
                .set_domain(crate::chart::plot::Input::SecondaryDomain, min, max);
            self
        }

        /// Caption the independent axis.
        pub fn secondary_title(mut self, title: impl Into<SharedString>) -> Self {
            self.plot.extra().secondary_title = Some(title.into());
            self
        }

        /// Format both the secondary ticks and the secondary tooltip values.
        pub fn secondary_format<S: Into<SharedString>>(mut self, format: impl Fn(f64) -> S + 'static) -> Self {
            self.plot.extra().secondary_format = Some(Rc::new(move |v| format(v).into()));
            self
        }
    };
}

macro_rules! rules {
    () => {
        /// Display a named threshold in the plot, tooltip and legend.
        pub fn named_reference_line(
            mut self,
            name: impl Into<SharedString>,
            value: impl ChartValue,
            color: impl Into<Hsla>,
        ) -> Self {
            let i = self.plot.extra().rules.len();
            let low = self.plot.scalar(crate::chart::plot::Input::Rule(i), value);
            if low.is_finite() {
                self.plot.extra().rules.push(plot::Rule {
                    name: name.into(),
                    low,
                    high: None,
                    color: color.into(),
                });
            }
            self
        }

        /// Shade an interval in primary axis units. Use a translucent color.
        pub fn reference_band(
            mut self,
            name: impl Into<SharedString>,
            from: impl ChartValue,
            to: impl ChartValue,
            color: impl Into<Hsla>,
        ) -> Self {
            let i = self.plot.extra().rules.len();
            let (a, b) = self.plot.band(i, from, to);
            if a.is_finite() && b.is_finite() {
                self.plot.extra().rules.push(plot::Rule {
                    name: name.into(),
                    low: a.min(b),
                    high: Some(a.max(b)),
                    color: color.into(),
                });
            }
            self
        }
    };
}
/// Direction of increasing values on a bar chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BarDirection {
    /// Positive bars rise from the bottom.
    #[default]
    Up,
    /// Positive bars grow down from the top.
    Down,
    /// Positive bars grow from left to right.
    Right,
    /// Positive bars grow from right to left.
    Left,
}

/// Resolved geometry passed to a bar fill callback.
#[derive(Clone, Copy)]
pub struct BarGeometry {
    /// Display row, or original input index on an ordinary row chart.
    pub index: usize,
    /// Original series slot, independent of legend visibility.
    pub series: usize,
    /// Actual window bounds after grouping and minimum length adjustment.
    pub bounds: Bounds<Pixels>,
    /// Plot area in the same window coordinates as `bounds`, excluding axes and legend.
    pub plot_bounds: Bounds<Pixels>,
    /// Source origin for a translated axis. `domain`, `data_range` and `span`
    /// are displacements from it. Pass source values through `coordinate`.
    pub origin: Option<ChartNumber>,
    /// Visible axis limits, including rounding or explicit limits.
    pub domain: (f64, f64),
    /// Extent of the plotted data on this axis before tick rounding, including the baseline.
    pub data_range: (f64, f64),
    /// Base and tip in axis units, cumulative for stacked bars.
    pub span: (f64, f64),
    /// Whether the bar uses a logarithmic value axis.
    pub logarithmic: bool,
    /// Direction of increasing values.
    pub direction: BarDirection,
    /// Fill chosen by the series or row.
    pub fill: ChartFill,
    /// Whether this segment increases the cumulative value.
    pub positive: bool,
}

macro_rules! bar_options {
    () => {
        /// Choose the positive value direction and the matching category axis.
        pub fn direction(mut self, direction: crate::BarDirection) -> Self {
            use crate::BarDirection::*;
            self.plot.category_axis = match direction {
                Up | Down => Axis::Horizontal,
                Left | Right => Axis::Vertical,
            };
            self.plot.extra().reverse = matches!(direction, Down | Left);
            self
        }

        /// Place the categories on the vertical axis.
        pub fn horizontal(self) -> Self {
            self.direction(crate::BarDirection::Right)
        }

        /// Resolve the final fill after measuring each painted bar. At subpixel
        /// spacing the callback receives the source rows of the visible extrema.
        /// The legend uses the original swatch.
        pub fn bar_fill<F: Into<ChartFill>>(mut self, fill: impl Fn(crate::BarGeometry) -> F + 'static) -> Self {
            self.plot.extra().bar_fill = Some(Box::new(move |mark| fill(mark).into()));
            self
        }

        /// Set the text at each visible bar end independently of the tooltip.
        /// Receives the source row, original series slot and value in source units.
        /// Stack ends receive the cumulative value. Empty text hides the label.
        pub fn bar_label<L: Into<SharedString>>(
            mut self,
            label: impl Fn(usize, usize, crate::ChartNumber) -> L + 'static,
        ) -> Self {
            self.plot.extra().bar_label = Some(Box::new(move |i, s, v| label(i, s, v).into()));
            self.value_labels(true)
        }

        /// Label each bar or the positive and negative totals of each stack.
        /// Vertical bars keep their labels even when adjacent labels overlap.
        pub fn value_labels(mut self, shown: bool) -> Self {
            self.plot.value_labels = shown;
            self
        }

        /// Limit the width of each bar. Use the theme default for invalid lengths.
        pub fn max_bar_width(mut self, width: impl Into<Pixels>) -> Self {
            let width = width.into();
            self.plot.max_bar_width = (width > px(0.) && f32::from(width).is_finite()).then_some(width);
            self
        }

        /// Set the radius of the outer corners. Zero gives square ends.
        pub fn bar_radius(mut self, radius: impl Into<Pixels>) -> Self {
            let radius = radius.into();
            self.plot.bar_corners = (radius >= px(0.) && f32::from(radius).is_finite()).then(|| Corners::all(radius));
            self
        }

        /// Set physical corner radii. Interior edges of stacked bars stay square.
        pub fn bar_corners(mut self, radii: Corners<Pixels>) -> Self {
            self.plot.bar_corners = Some(radii.map(|&r| nonnegative(r)));
            self
        }

        /// Add space at both ends of the category axis, in logical pixels.
        pub fn bar_outer_padding(mut self, padding: impl Into<Pixels>) -> Self {
            self.plot.extra().outer_padding = nonnegative(padding.into());
            self
        }

        /// Give each nonzero bar or stack segment a minimum visible length. Values stay unchanged.
        pub fn min_length(mut self, length: impl Into<Pixels>) -> Self {
            self.plot.min_length = nonnegative(length.into());
            self
        }

        /// Set the gap between grouped bars in logical pixels. The default uses
        /// the theme's s2 spacing when the bars have enough room.
        pub fn bar_gap(mut self, gap: impl Into<Pixels>) -> Self {
            self.plot.extra().bar_gap = Some(nonnegative(gap.into()));
            self
        }
        /// Set the fraction of each category occupied by the bar group, from zero to one.
        pub fn bar_ratio(mut self, ratio: f32) -> Self {
            if ratio.is_finite() {
                self.plot.extra().bar_ratio = Some(ratio.clamp(0., 1.));
            }
            self
        }
    };
}
macro_rules! candle_options {
    () => {
        /// Set the candle body's fraction of its time interval.
        pub fn body_width_ratio(mut self, ratio: f32) -> Self {
            if ratio.is_finite() {
                self.plot.extra().body_ratio = Some(ratio.clamp(0., 1.));
            }
            self
        }
        /// Limit candle bodies to a logical pixel width.
        pub fn max_candle_width(mut self, width: impl Into<Pixels>) -> Self {
            self.plot.extra().candle_width = Some(nonnegative(width.into()).max(px(1.)));
            self
        }
    };
}

macro_rules! cartesian_series {
    ($name:ident) => {
        impl<T> $name<T> {
            fn series_values<V: ChartValue>(&mut self, read: impl Fn(&T) -> V) -> Vec<f64> {
                self.plot
                    .column(self.marks.next_series(), self.data.iter().map(read))
            }

            /// A compact plot without retained identity, cursor, animation, legend or axes.
            pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
                Self::build(None, data)
                    .x_axis(false)
                    .y_axis(false)
                    .grid(false)
                    .legend(false)
            }

            /// Overlay a line in the primary units, excluding it from stacks and totals.
            pub fn line_series<V: ChartValue>(
                mut self,
                series: impl Into<ChartSeries>,
                value: impl Fn(&T) -> V,
            ) -> Self {
                self.marks.overlay(
                    series.into(),
                    self.plot
                        .column(self.marks.next_overlay(), self.data.iter().map(value)),
                    false,
                    None,
                );
                self
            }

            /// Add a trailing mean over complete windows in display order. Missing samples break a window.
            pub fn moving_average<V: ChartValue>(
                mut self,
                series: impl Into<ChartSeries>,
                periods: usize,
                value: impl Fn(&T) -> V,
            ) -> Self {
                self.marks.overlay(
                    series.into(),
                    self.plot
                        .column(self.marks.next_overlay(), self.data.iter().map(value)),
                    false,
                    Some(periods.max(1)),
                );
                self
            }

            /// Overlay a line on an independent value scale.
            pub fn secondary_series<V: ChartValue>(
                mut self,
                series: impl Into<ChartSeries>,
                value: impl Fn(&T) -> V,
            ) -> Self {
                self.marks.overlay(
                    series.into(),
                    self.plot
                        .column(self.marks.next_overlay(), self.data.iter().map(value)),
                    true,
                    None,
                );
                self
            }

            secondary_axis!();

            rules!();
        }
    };
}

mod element;
mod plot;

cartesian_series!(BarChart);
cartesian_series!(LineChart);
cartesian_series!(AreaChart);
cartesian_series!(ScatterChart);

tooltip_total!(ScatterChart);
series!(ScatterChart, marks);
tooltip_total!(BarChart);
tooltip_total!(LineChart);
tooltip_total!(AreaChart);

series!(BarChart, marks);
series!(LineChart, marks);
series!(AreaChart, marks);

impl<T> BarChart<T> {
    bar_options!();

    /// Group subpixel categories by device column and keep the extremes
    /// on either side of the baseline. Disable to paint individual bars even
    /// where they overlap. Keyboard navigation always uses the input rows.
    pub fn aggregate_bars(mut self, enabled: bool) -> Self {
        self.plot.extra().exact_bars = !enabled;
        self
    }

    /// Keep only the context needed to format bar ends. The label callback
    /// receives that context, the original series slot and the value or stack total.
    pub fn bar_label_by_row<C: 'static, L: Into<SharedString>>(
        self,
        read: impl Fn(&T) -> C,
        label: impl Fn(&C, usize, ChartNumber) -> L + 'static,
    ) -> Self {
        let start = self.plot.source_start();
        let context: Vec<_> = self.data.iter().map(read).collect();
        self.bar_label(move |i, s, v| label(&context[i - start], s, v))
    }

    /// Project row context once, then resolve the fill with the final bar geometry.
    /// Use `Clone::clone` to keep a whole owned row, or extract just the fields
    /// needed at paint time. Sorting and filtering preserve the original mapping.
    /// The last `bar_fill` or `bar_fill_by_row` wins.
    pub fn bar_fill_by_row<C: 'static, F: Into<ChartFill>>(
        self,
        read: impl Fn(&T) -> C,
        fill: impl Fn(&C, BarGeometry) -> F + 'static,
    ) -> Self {
        let context: Vec<_> = self.data.iter().map(read).collect();
        let start = self.plot.source_start();
        self.bar_fill(move |mark| fill(&context[mark.index - start], mark))
    }

    /// Override the color of each row's value labels, including stack totals.
    pub fn label_color(mut self, color: impl Fn(&T) -> Hsla) -> Self {
        self.plot.extra().label_colors = self.data.iter().map(color).collect();
        self
    }

    /// Add one series with a separate (name, value, fill) per row. The legend lists each
    /// distinct name and fill in order of first appearance among finite values.
    pub fn series_by_row<L, V, F>(mut self, read: impl Fn(&T) -> (L, V, F)) -> Self
    where
        L: Into<SharedString>,
        V: ChartValue,
        F: Into<ChartFill>,
    {
        let mut keys = Vec::with_capacity(self.data.len());
        let values = self.plot.column(
            self.marks.next_series(),
            self.data.iter().map(|row| {
                let (name, value, fill) = read(row);
                keys.push((name.into(), fill.into()));
                value
            }),
        );
        self.marks.push_rows(keys, values);
        self
    }

    /// Draw unnamed targets without adding a legend or tooltip row.
    pub fn target_tick<V: ChartValue>(self, value: impl Fn(&T) -> V) -> Self {
        self.target("", value)
    }

    /// Mark one target across each group or stack. Non-finite targets are omitted.
    /// Targets affect the automatic axis range but never add to a stack.
    pub fn target<V: ChartValue>(mut self, name: impl Into<SharedString>, value: impl Fn(&T) -> V) -> Self {
        let values = self.plot.column(Input::Target, self.data.iter().map(value));
        self.marks.target = Some((name.into(), values));
        self
    }

    /// Override the target ticks' color. Defaults to the theme foreground.
    pub fn target_color(mut self, color: impl Into<Hsla>) -> Self {
        self.marks.target_color = Some(color.into());
        self
    }

    /// Stack the series in one bar per category instead of placing them side by side.
    pub fn stacked(mut self) -> Self {
        self.marks.stacked = true;
        self
    }
}

impl<T> LineChart<T> {
    /// Hide both axes, the grid and legend, and disable interaction for a compact trend.
    /// Set the height with `.h(...)`. Later builder calls can re-enable individual features.
    pub fn sparkline(self) -> Self {
        self.x_axis(false)
            .y_axis(false)
            .grid(false)
            .legend(false)
            .interactive(false)
    }

    /// Join the points with straight segments.
    pub fn linear(mut self) -> Self {
        self.marks.curve = Curve::Linear;
        self
    }

    /// Hold each value until the next category.
    pub fn step(mut self) -> Self {
        self.marks.curve = Curve::Step;
        self
    }

    /// Mark every point with a dot.
    pub fn dots(mut self) -> Self {
        self.marks.dots = true;
        self
    }
}

impl<T> AreaChart<T> {
    /// Stack each series on the one before it instead of overlapping them.
    pub fn stacked(mut self) -> Self {
        self.marks.stacked = true;
        self
    }

    /// Join the points with straight segments.
    pub fn linear(mut self) -> Self {
        self.marks.curve = Curve::Linear;
        self
    }

    /// Hold each value until the next category.
    pub fn step(mut self) -> Self {
        self.marks.curve = Curve::Step;
        self
    }
}

impl<T> CandlestickChart<T> {
    candle_options!();
    /// A static plot with no cursor, axes or grid by default.
    pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
        Self::build(None, data).x_axis(false).y_axis(false).grid(false)
    }

    fn price<V: ChartValue>(mut self, field: Input, value: impl Fn(&T) -> V) -> Self {
        let mut prices = self.marks.prices.iter_mut();
        self.plot.read(field, self.data.iter().map(value), |v| {
            field.set_price(prices.next().unwrap(), v);
        });
        self
    }

    /// Read the price at the start of the period.
    pub fn open<V: ChartValue>(self, value: impl Fn(&T) -> V) -> Self {
        self.price(Input::Open, value)
    }

    /// Read the highest price of the period.
    pub fn high<V: ChartValue>(self, value: impl Fn(&T) -> V) -> Self {
        self.price(Input::High, value)
    }

    /// Read the lowest price of the period.
    pub fn low<V: ChartValue>(self, value: impl Fn(&T) -> V) -> Self {
        self.price(Input::Low, value)
    }

    /// Read the price at the end of the period.
    pub fn close<V: ChartValue>(self, value: impl Fn(&T) -> V) -> Self {
        self.price(Input::Close, value)
    }

    /// Color candles that close above their open. The default is the theme's success color.
    pub fn rising(mut self, color: impl Into<Hsla>) -> Self {
        self.marks.trend.rising = Some(color.into());
        self
    }

    /// Color candles that close below their open. The default is the theme's destructive color.
    pub fn falling(mut self, color: impl Into<Hsla>) -> Self {
        self.marks.trend.falling = Some(color.into());
        self
    }
}

macro_rules! parts {
    ($name:ident) => {
        impl<T> $name<T> {
            /// Give each part a stable, unique ID for keyboard navigation across data changes.
            pub fn row_id<K: Into<ElementId>>(mut self, id: impl Fn(&T) -> K) -> Self {
                self.parts.row_ids = self.data.iter().map(|row| id(row).into()).collect();
                self
            }

            activation!(parts);

            /// Draw formatted values where they fit. Narrow sectors use leader lines when there is room beside the pie.
            pub fn value_labels(mut self, shown: bool) -> Self {
                self.parts.value_labels = shown;
                self
            }

            /// Read the name shown in the legend and the tooltip.
            pub fn label<L: Into<SharedString>>(mut self, label: impl Fn(&T) -> L) -> Self {
                slices::set_column(&mut self.parts.labels, &self.data, |row| label(row).into());
                self
            }

            /// Project each row to a name, value and fill, as in a per-row bar series.
            pub fn series_by_row<L: Into<SharedString>, V: ChartValue, F: Into<ChartFill>>(
                mut self,
                read: impl Fn(&T) -> (L, V, F),
            ) -> Self {
                self.parts.labels.clear();
                self.parts.values.clear();
                self.parts.fills.clear();
                self.parts.fills.reserve_exact(self.data.len());
                for row in &self.data {
                    let (label, value, fill) = read(row);
                    self.parts.labels.push(label.into());
                    self.parts.values.push(value.into_chart_value());
                    self.parts.fills.push(fill.into());
                }
                self
            }

            /// Add the sum of visible parts to the tooltip, excluding unused capacity and the target.
            pub fn tooltip_total(mut self, name: impl Into<SharedString>) -> Self {
                self.parts.options.edit().total = Some(name.into());
                self
            }

            /// Read the amount each part stands for.
            pub fn value<V: ChartValue>(mut self, value: impl Fn(&T) -> V) -> Self {
                slices::set_column(&mut self.parts.values, &self.data, |row| {
                    value(row).into_chart_value()
                });
                self
            }

            /// Choose each part's color. By default parts take the theme's chart palette in order.
            pub fn color<H: Into<Hsla>>(self, color: impl Fn(&T) -> H) -> Self {
                self.fill(|row| ChartFill::solid(color(row)))
            }

            /// Choose a fill for each part. The last call to `.color` or `.fill` wins.
            pub fn fill<F: Into<ChartFill>>(mut self, fill: impl Fn(&T) -> F) -> Self {
                self.parts.fills = self.data.iter().map(|row| fill(row).into()).collect();
                self
            }

            legend_options!(parts);

            /// Show or hide the legend.
            pub fn legend(mut self, shown: bool) -> Self {
                self.parts.legend = shown;
                self
            }

            chart_options!(
                parts,
                "Format amounts in the tooltip and for assistive technology.",
                "Let the pointer and the arrow keys show the value of a part. Enabled by default.",
            );
        }

        impl<T> Styled for $name<T> {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.parts.style
            }
        }
    };
}

/// A circle divided among rows by their share of the total. Rows without a positive value
/// are left out. The chart fills its parent's width and is 240 px tall, legend included.
#[must_use]
pub struct PieChart<T> {
    data: Vec<T>,
    parts: Slices,
    hole: f32,
}

parts!(PieChart);

impl<T> PieChart<T> {
    tooltip_by_row!();
    auto_id!();
    /// A static pie without a cursor, retained identity or legend.
    pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
        Self {
            data: data.into_iter().collect(),
            parts: Slices::new(None, false),
            hole: 0.,
        }
    }

    fn design(&mut self) -> &mut pie::PieStyle {
        self.parts.pie.get_or_insert_with(Default::default)
    }
    /// Leave this many degrees between slices. A narrow slice keeps at least 10% of its sweep.
    pub fn pad_angle(mut self, degrees: f32) -> Self {
        if degrees.is_finite() {
            self.design().pad = degrees.clamp(0., 360.) / 360.;
        }
        self
    }
    /// Limit the outer radius in logical pixels.
    pub fn outer_radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.design().radius = Some(nonnegative(radius.into()));
        self
    }
    /// Set inner and outer radii as fractions of the available radius per input row.
    /// This overrides the uniform hole. Both fractions are clamped to the unit interval.
    pub fn slice_radii(mut self, read: impl Fn(&T) -> (f32, f32)) -> Self {
        self.design().radii = self
            .data
            .iter()
            .map(|row| {
                let (a, b) = read(row);
                if !a.is_finite() || !b.is_finite() {
                    return (0., 1.);
                }
                let b = b.clamp(0., 1.);
                (a.clamp(0., b), b)
            })
            .collect();
        self
    }
    /// Show custom text on leader lines, independently of legend and tooltip names.
    /// Replaces automatic value labels. Labels without room are omitted.
    pub fn slice_label<L: Into<SharedString>>(mut self, label: impl Fn(&T) -> L) -> Self {
        self.design().labels = self.data.iter().map(|row| label(row).into()).collect();
        self
    }
    /// Color each outside label's leader by its source row.
    pub fn label_line_color(mut self, color: impl Fn(&T) -> Hsla) -> Self {
        self.design().line_colors = self.data.iter().map(color).collect();
        self
    }
    /// Override the automatic value label color.
    pub fn label_color(mut self, color: impl Into<Hsla>) -> Self {
        self.design().label_color = Some(color.into());
        self
    }
    /// Set the space between leader lines and outside labels.
    pub fn label_gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.design().gap = Some(nonnegative(gap.into()));
        self
    }

    /// Give each positive slice a minimum angle in degrees. Shares retain their data values.
    pub fn min_angle(mut self, degrees: f32) -> Self {
        self.parts.min_angle = if degrees.is_finite() {
            degrees.clamp(0., 360.)
        } else {
            0.
        };
        self
    }

    /// Draw one slice per row, clockwise from twelve o'clock.
    pub fn new(id: impl Into<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
        let data: Vec<_> = data.into_iter().collect();
        Self {
            parts: Slices::new(Some(id.into()), true),
            data,
            hole: 0.,
        }
    }

    /// Center a single line, e.g. a formatted total, inside the donut hole if it fits.
    pub fn center_label(mut self, text: impl Into<SharedString>) -> Self {
        self.parts.center = Some(text.into());
        self
    }

    /// Leave a hole of 60% of the radius in the middle.
    pub fn donut(self) -> Self {
        self.inner_radius(0.6)
    }

    /// Set the hole as a share of the radius, from 0 for a full pie up to 0.95.
    pub fn inner_radius(mut self, share: f32) -> Self {
        self.hole = if share.is_finite() { share } else { 0. };
        self
    }
}

chart_element!(PieChart, parts, hole);

impl<T: 'static> RenderOnce for PieChart<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.parts.render(slices::Shape::Pie(self.hole), window, cx)
    }
}

/// A single horizontal track divided among positive, finite rows. The track is 12 px tall
/// by default. Use `.h(...)` to size the chart and `.legend(true)` to show the key below.
#[must_use]
pub struct SegmentedBar<T> {
    data: Vec<T>,
    parts: Slices,
    track: Track,
}

parts!(SegmentedBar);

impl<T> SegmentedBar<T> {
    tooltip_by_row!();
    auto_id!();
    /// A track without a persistent ID, cursor, animation or Tab stop, suitable for a table cell.
    pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
        Self::build(None, data)
    }

    /// Draw one segment per row from left to right.
    pub fn new(id: impl Into<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
        Self::build(Some(id.into()), data)
    }

    fn build(id: Option<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
        Self {
            parts: Slices::new(id, false),
            data: data.into_iter().collect(),
            track: Track::default(),
        }
        .h_auto()
    }

    /// Request a minimum visible width per positive segment without changing percentages.
    pub fn min_length(mut self, length: impl Into<Pixels>) -> Self {
        self.track.min_length = nonnegative(length.into());
        self
    }

    /// Separate segments by this many logical pixels, reducing the gap on narrow tracks.
    pub fn segment_gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.track.gap = nonnegative(gap.into());
        self
    }

    /// Draw an unnamed target without adding a legend or tooltip row.
    pub fn target_tick(self, amount: impl ChartValue) -> Self {
        self.target("", amount)
    }

    /// Reserve room for at least this amount. Larger totals extend the scale.
    /// Percentages use the largest of this capacity, the target and the sum of the parts.
    pub fn capacity(mut self, amount: impl ChartValue) -> Self {
        self.track.capacity = amount.into_chart_value();
        self
    }

    /// Draw a tick at this amount and include it in the scale, legend and tooltip.
    /// Negative and non-finite targets are ignored.
    pub fn target(mut self, name: impl Into<SharedString>, amount: impl ChartValue) -> Self {
        self.track.target = Some((name.into(), amount.into_chart_value()));
        self
    }

    /// Override the target tick's color. Defaults to the theme foreground.
    pub fn target_color(mut self, color: impl Into<Hsla>) -> Self {
        self.track.target_color = Some(color.into());
        self
    }
}

chart_element!(SegmentedBar, parts, track);

impl<T: 'static> RenderOnce for SegmentedBar<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.parts.render(slices::Shape::Bar(self.track), window, cx)
    }
}

/// Series compared across spokes that share one scale from zero at the center. Each row is
/// a spoke. The chart fills its parent's width and is 240 px tall, legend included.
/// A missing value breaks the outline and leaves that series unfilled.
#[must_use]
pub struct RadarChart<T> {
    data: Vec<T>,
    plot: Radar,
}

impl<T> RadarChart<T> {
    fn series_values<V: ChartValue>(&self, read: impl Fn(&T) -> V) -> Vec<f64> {
        read_values(&self.data, read)
    }

    tooltip_by_row!();
    /// Limit the outer radius in logical pixels.
    pub fn outer_radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.plot.radius = Some(nonnegative(radius.into()));
        self
    }
    /// Use GPUI elements in place of text around the perimeter. Keep a text
    /// label for each row for keyboard details and accessible descriptions.
    pub fn label_element<E: IntoElement>(mut self, element: impl Fn(&T) -> E) -> Self {
        self.plot.elements = self.data.iter().map(|row| element(row).into_any_element()).collect();
        self
    }
    /// Override the spoke label color.
    pub fn label_color(mut self, color: impl Into<Hsla>) -> Self {
        self.plot.label_color = Some(color.into());
        self
    }
    /// Set the space between the perimeter and the spoke labels.
    pub fn label_gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.plot.label_gap = Some(nonnegative(gap.into()));
        self
    }
    auto_id!();
    /// Draw one spoke per row, clockwise from twelve o'clock.
    pub fn new(id: impl Into<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
        Self::build(Some(id.into()), data)
    }

    /// A static chart without a cursor, retained identity or animation.
    pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
        Self::build(None, data).legend(false)
    }

    fn build(id: Option<ElementId>, data: impl IntoIterator<Item = T>) -> Self {
        let data: Vec<T> = data.into_iter().collect();
        Self {
            plot: Radar {
                elements: Vec::new(),
                label_gap: None,
                label_color: None,
                radius: None,
                options: Default::default(),
                activate: None,
                tooltip_position: ChartTooltipPosition::Auto,
                id,
                name: None,
                labels: vec![SharedString::default(); data.len()],
                row_ids: Vec::new(),
                series: Vec::new(),
                max: None,
                levels: 4,
                grid: true,
                dots: false,
                legend: None,
                controls: Default::default(),
                legend_layout: Default::default(),
                interaction: common::Interaction::new(true),
                appear: false,
                format: None,
                tooltip: None,
                style: StyleRefinement::default(),
            },
            data,
        }
    }

    /// Give each row a stable, unique ID for keyboard navigation across data changes.
    pub fn row_id<K: Into<ElementId>>(mut self, id: impl Fn(&T) -> K) -> Self {
        self.plot.row_ids = self.data.iter().map(|row| id(row).into()).collect();
        self
    }

    activation!(plot);

    /// Read the name written at the end of each spoke.
    pub fn label<L: Into<SharedString>>(mut self, label: impl Fn(&T) -> L) -> Self {
        self.plot.labels = self.data.iter().map(|row| label(row).into()).collect();
        self
    }

    /// Fix the value at the end of every spoke. By default it is a round value above the data.
    pub fn max(mut self, max: impl ChartValue) -> Self {
        self.plot.max = Some(max.into_chart_value());
        self
    }

    /// Draw up to this many rings (1 to 256, default 4), at most one per logical pixel.
    pub fn levels(mut self, levels: usize) -> Self {
        self.plot.levels = levels.clamp(1, radar::MAX_LEVELS);
        self
    }

    /// Show the grid rings and spokes. Enabled by default.
    pub fn grid(mut self, grid: bool) -> Self {
        self.plot.grid = grid;
        self
    }

    /// Mark every value with a dot.
    pub fn dots(mut self) -> Self {
        self.plot.dots = true;
        self
    }

    chart_options!(
        plot,
        "Format values in the tooltip and for assistive technology.",
        "Let the pointer and the arrow keys show the values of a spoke. Enabled by default.",
    );
}

series!(RadarChart, plot);

impl<T> Styled for RadarChart<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.plot.style
    }
}

chart_element!(RadarChart, plot);

impl<T: 'static> RenderOnce for RadarChart<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.plot.render(window, cx)
    }
}

/// A flow diagram. Each row is a link from one node ID to another, and a band as thick
/// as its amount joins them. Nodes are placed in columns by how far they are from a source.
/// Links that would close a cycle are left out. The chart fills its parent's width and is
/// 240 px tall.
#[must_use]
pub struct SankeyChart<T> {
    data: Vec<T>,
    flow: Flow,
}

impl<T> SankeyChart<T> {
    auto_id!();
    /// Draw one band per valid link. Set `.source()`, `.target()` and `.value()`.
    /// Links with blank endpoints are skipped. Nodes follow their first appearance.
    pub fn new(id: impl Into<ElementId>, links: impl IntoIterator<Item = T>) -> Self {
        Self::build(Some(id.into()), links)
    }

    /// A static chart without a cursor, retained identity or animation.
    pub fn new_static(data: impl IntoIterator<Item = T>) -> Self {
        Self::build(None, data)
    }

    fn build(id: Option<ElementId>, links: impl IntoIterator<Item = T>) -> Self {
        let data: Vec<T> = links.into_iter().collect();
        Self {
            flow: Flow {
                design: Default::default(),
                options: Default::default(),
                activate: None,
                tooltip_position: ChartTooltipPosition::Auto,
                id,
                name: None,
                links: vec![Link::empty(); data.len()],
                node_label: None,
                node_width: px(12.),
                node_gap: None,
                interaction: common::Interaction::new(true),
                appear: false,
                format: None,
                tooltip: None,
                style: StyleRefinement::default(),
            },
            data,
        }
    }

    activation!(flow);

    /// Read the stable ID of the node each link leaves. The ID is also the default label.
    pub fn source<L: Into<SharedString>>(mut self, id: impl Fn(&T) -> L) -> Self {
        for (link, row) in self.flow.links.iter_mut().zip(&self.data) {
            link.source = id(row).into();
        }
        self
    }

    /// Read the stable ID of the node each link enters. The ID is also the default label.
    pub fn target<L: Into<SharedString>>(mut self, id: impl Fn(&T) -> L) -> Self {
        for (link, row) in self.flow.links.iter_mut().zip(&self.data) {
            link.target = id(row).into();
        }
        self
    }

    /// Read the amount that flows along each link.
    pub fn value<V: ChartValue>(mut self, value: impl Fn(&T) -> V) -> Self {
        for (link, row) in self.flow.links.iter_mut().zip(&self.data) {
            link.value = value(row).into_chart_value();
        }
        self
    }

    /// Display a name for each distinct node ID. Different nodes may share a
    /// label. Renaming a node preserves its links and keyboard selection.
    pub fn node_label<L: Into<SharedString>>(mut self, label: impl Fn(&str) -> L + 'static) -> Self {
        self.flow.node_label = Some(Box::new(move |id| label(id).into()));
        self
    }

    /// Replace the displayed label with styled lines per node ID and raw throughput.
    /// The node name is still used by tooltips and assistive technology.
    pub fn node_labels(mut self, lines: impl Fn(&str, f64) -> Vec<SankeyLabel> + 'static) -> Self {
        self.flow.design.lines = Some(Box::new(lines));
        self
    }

    /// Align nodes within their legal column range.
    pub fn node_align(mut self, align: SankeyAlign) -> Self {
        self.flow.design.layout.align = align;
        self
    }
    /// Set the number of layout relaxation passes, capped at 64.
    pub fn iterations(mut self, n: usize) -> Self {
        self.flow.design.layout.iterations = n.min(64);
        self
    }
    /// Set the mapping from amounts to link widths. Tooltips keep raw values.
    pub fn value_scale(mut self, scale: SankeyValueScale) -> Self {
        self.flow.design.layout.scale = scale;
        self
    }
    /// Override each node's color by stable node ID.
    pub fn node_color(mut self, color: impl Fn(&str) -> Hsla + 'static) -> Self {
        self.flow.design.node_color = Some(Box::new(color));
        self
    }
    /// Round node rectangles with a logical pixel radius.
    pub fn node_corner_radius(mut self, radius: impl Into<Pixels>) -> Self {
        self.flow.design.radius = nonnegative(radius.into());
        self
    }
    /// Set the minimum visible ribbon width without changing the amounts.
    pub fn min_link_width(mut self, width: impl Into<Pixels>) -> Self {
        self.flow.design.min_width = nonnegative(width.into());
        self
    }
    /// Set ribbon opacity before hover emphasis.
    pub fn link_opacity(mut self, opacity: f32) -> Self {
        if opacity.is_finite() {
            self.flow.design.opacity = opacity.clamp(0., 1.);
        }
        self
    }
    /// Set the distance between nodes and labels.
    pub fn label_gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.flow.design.gap = Some(nonnegative(gap.into()));
        self
    }

    /// Set the width of the node rectangles. The default is 12 px.
    pub fn node_width(mut self, width: impl Into<Pixels>) -> Self {
        self.flow.node_width = width.into();
        self
    }

    /// Set the space between nodes in a column. Defaults to the theme's s12 spacing.
    pub fn node_gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.flow.node_gap = Some(nonnegative(gap.into()));
        self
    }

    chart_options!(
        flow,
        "Format amounts in the tooltip and for assistive technology.",
        "Let the pointer and the arrow keys show the links of a node. Enabled by default.",
    );
}

impl<T> Styled for SankeyChart<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.flow.style
    }
}

chart_element!(SankeyChart, flow);

impl<T: 'static> RenderOnce for SankeyChart<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.flow.render(window, cx)
    }
}
