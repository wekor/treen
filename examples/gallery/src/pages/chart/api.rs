//! Chart builders, fills and numeric conversions, grouped by receiver.

use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{Collapsible, IconName, selectable_text};

use crate::{Gallery, pages::Examples, tr};

const COMMON: &str = "new  auto  new_static  accessibility_label  value_format  tooltip_value  tooltip_content  tooltip_position  interactive  tab_stop  appear  appear_key  animate_changes  status  selected  selected_id  on_selection_change  on_activate";
const ROW: &str = "row_id  label  tooltip_value_by_row";
const AXES: &str = "selected_mark  number_format  y_domain  y_ticks  y_tick_step  y_tick_values  y_tick_format  reference_line  grid  grid_dashed  grid_columns  x_axis  y_axis  y_axis_inside  y_padding  y_log  y_axis_title  y_unit  x_axis_title  viewport";
const CATEGORIES: &str = "new_visible  category_count  x_value  x_time  x_domain  x_tick_format  x_tick_count  x_tick_indices  x_keep_last  tooltip_title";
const TOTALS: &str = "tooltip_total  tooltip_total_by";
const MIXED: &str = "line_series  moving_average  secondary_series  secondary_domain  secondary_title  secondary_format  named_reference_line  reference_band";
const LEGEND: &str = "legend  legend_position  legend_align  legend_height  interactive_legend  hidden_series  hidden_series_ids  on_legend_change  on_legend_toggle  legend_content";
const SERIES: &str = "series  series_with_color  series_with_fill  series_with_style";
const PARTS: &str = "value  color  fill  series_by_row  value_labels  tooltip_total";

const METHODS: &[(&str, &[&str])] = &[
    (
        "BarChart",
        &[
            ROW,
            SERIES,
            LEGEND,
            "series_by_row  horizontal  direction  bar_fill  bar_fill_by_row  bar_label  bar_label_by_row  aggregate_bars  stacked  target  target_color",
            "value_labels  max_bar_width  bar_radius  bar_corners  bar_gap  bar_ratio  bar_outer_padding  label_color  min_length  target_tick",
            AXES,
            CATEGORIES,
            TOTALS,
            MIXED,
        ],
    ),
    (
        "LineChart",
        &[
            ROW,
            SERIES,
            LEGEND,
            "linear  step  dots  sparkline",
            AXES,
            CATEGORIES,
            TOTALS,
            MIXED,
        ],
    ),
    (
        "AreaChart",
        &[
            ROW,
            SERIES,
            LEGEND,
            "stacked  linear  step",
            AXES,
            CATEGORIES,
            TOTALS,
            MIXED,
        ],
    ),
    ("ScatterChart", &[ROW, SERIES, LEGEND, AXES, CATEGORIES, TOTALS, MIXED]),
    (
        "PieChart",
        &[
            ROW,
            PARTS,
            LEGEND,
            "donut  inner_radius  outer_radius  slice_radii  slice_label  center_label  min_angle  pad_angle  label_gap  label_color  label_line_color",
        ],
    ),
    (
        "SegmentedBar",
        &[
            ROW,
            PARTS,
            LEGEND,
            "capacity  target  target_tick  target_color  segment_gap  min_length",
        ],
    ),
    (
        "RadarChart",
        &[
            ROW,
            SERIES,
            LEGEND,
            "max  levels  grid  dots  label_element  outer_radius  label_gap  label_color",
        ],
    ),
    (
        "CandlestickChart",
        &[
            ROW,
            "open  high  low  close  rising  falling  body_width_ratio  max_candle_width",
            AXES,
            CATEGORIES,
        ],
    ),
    (
        "SankeyChart",
        &[
            "source  target  value  node_label  node_labels  node_width  node_gap  node_align  iterations  value_scale  node_color  node_corner_radius  min_link_width  link_opacity  label_gap",
        ],
    ),
    (
        "LayerChart",
        &[
            AXES,
            LEGEND,
            "layer  validate  horizontal  direction  bar_fill  bar_label  target  moving_average  time_axis  x_domain  x_tick_format  x_tick_count  x_tick_indices  x_keep_last  secondary_domain  secondary_title  secondary_format  on_point_activate",
            "value_labels  max_bar_width  bar_gap  bar_ratio  bar_outer_padding  bar_radius  bar_corners  min_length  body_width_ratio  max_candle_width",
            "named_reference_line  reference_band  tooltip_total",
        ],
    ),
    (
        "ChartLayer",
        &[
            "bars  line  area  scatter  candles  target  moving_average  custom  validate  secondary  sample_buckets  linear  smooth  step  dots  stacked",
        ],
    ),
    ("ChartPoint", &["x  occurrence  series_id  point_id"]),
    (
        "Plot",
        &[
            "bounds  category_axis  x  y  series_id  stroke  fill  active  progress  samples  point  point_id  source_index  child_at  hit  hit_rect  hit_polygon  hit_test  paint_path",
        ],
    ),
    ("Scale", &["linear  logarithmic  domain  range  map  invert"]),
    ("Shape", &["prepaint  paint  hover"]),
    (
        "PlotRenderer",
        &["update  describe  prepaint  paint  cursor_marks  intrinsic_height  actionable  draws_labels"],
    ),
    (
        "PlotView",
        &[
            "new  new_static  row_ids  vertical  accessibility_label  appear",
            "tab_stop  selected  selected_id  on_selection_change  on_activate",
        ],
    ),
    ("ChartScale", &["project"]),
    ("ScaleValue", &["fraction"]),
    ("LinearScale", &["new  normalize  project"]),
    ("PointScale", &["new  nearest_index  project"]),
    ("BandScale", &["new  padding  bandwidth  nearest_index  project"]),
    ("OrdinalScale", &["new  project"]),
    ("ChartAxis", &["new  ticks  paint_grid  paint_labels"]),
    ("ChartPath", &["line  area  sector"]),
    ("ChartCurve", &["Linear  Smooth  Step"]),
    ("PathScope", &["with"]),
    ("PathCache", &["retain_outlines  reserve  paint"]),
    ("BarDirection", &["Up  Down  Left  Right"]),
    (
        "BarGeometry",
        &[
            "index  series  direction  bounds  plot_bounds  origin  domain  data_range  span  logarithmic  fill  positive",
            "coordinate  gradient  gradient_between  gradient_position",
        ],
    ),
    ("ChartLayerError", &["Stack  Curve  Period  CandleDirection"]),
    ("SankeyLabel", &["new  color  font_size"]),
    ("SankeyAlign", &["Left  Right  Center  Justify"]),
    ("SankeyValueScale", &["Linear  Sqrt"]),
    (
        "ChartData",
        &[
            "new  relative  bounded  keyed  bounded_keyed  push  push_keyed  extend  extend_keyed  replace  replace_keyed  len  is_empty  point  point_value  point_id  nearest",
        ],
    ),
    (
        "ChartViewport",
        &[
            "new  domain  set_domain  range  set_range  set_min_span  ranges  set_value_domain  set_value_range  set_min_value_span  zoom  zoom_values  pan  pan_values  selection  set_selection  cursor  reset  entity",
        ],
    ),
    (
        "ChartAction",
        &[
            "PreviousPoint  NextPoint  FirstPoint  LastPoint  ZoomIn  ZoomOut  Reset  Previous  Next  StartSelection  EndSelection  ZoomValuesIn  ZoomValuesOut  ZoomSelection  ClearSelection",
        ],
    ),
    ("ChartView", &["new  set_data"]),
    (
        "ChartFill",
        &["solid  striped  stripes  checkerboard  gradient  native  paint  swatch  legend_item"],
    ),
    ("ChartSeries", &["new  id  fill  stroke"]),
    ("ChartStroke", &["new  dashed  path  color"]),
    ("ChartStatus", &["Auto  Empty  Loading  Error"]),
    ("ChartLegendItem", &["id  index  name  fill  visible"]),
    ("ChartLegendChange", &["index  visible"]),
    ("SegmentScale", &["from_rows  from_totals  include  capacity"]),
    ("ChartTime", &["unix_millis"]),
    ("ChartTooltip", &["index  label  rows  place"]),
    (
        "ChartTooltipRow",
        &["name  value  formatted  value_color  series_id  point_id"],
    ),
    ("ChartActivation", &["index  row_id  series  series_id"]),
    ("ChartTooltipPosition", &["Auto  Above  Beside  Left  Right  Below"]),
    ("ChartLegendPosition", &["Top  Bottom  Right"]),
    ("ChartValue", &["into_chart_value  into_chart_number"]),
    ("ChartNumber", &["offset  at"]),
];

pub(crate) fn reference(examples: &Examples, cx: &mut Context<Gallery>) -> Collapsible {
    let open = examples.chart_api_open;
    Collapsible::new("chart-api", tr("chart.api"))
        .icon(IconName::Code)
        .open(open)
        .on_open_change(cx.listener(|gallery, &open, _, cx| {
            gallery.examples.chart_api_open = open;
            cx.notify();
        }))
        .when(open, |panel| {
            let t = cx.theme();
            let s = t.space();
            let row = |title: SharedString, methods: SharedString| {
                div()
                    .id(title.clone())
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(s.s12)
                    .px(s.s16)
                    .py(s.s10)
                    .font_family(t.font().mono.clone())
                    .text_xs()
                    .line_height(relative(1.6))
                    .child(
                        div()
                            .w(px(132.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(selectable_text("type", title)),
                    )
                    .child(div().flex_1().min_w_0().child(selectable_text("methods", methods)))
            };
            panel.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .rounded(t.radius().r10)
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.border)
                    .child(row(tr("chart.common"), COMMON.into()).bg(t.muted))
                    .children(METHODS.iter().map(|&(name, groups)| {
                        row(name.into(), groups.join("  ").into())
                            .border_t_1()
                            .border_color(t.border)
                    })),
            )
        })
}
