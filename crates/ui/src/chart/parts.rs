//! Pieces every chart shares: the legend, text shaping, tooltips and path caching.

use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    rc::{Rc, Weak},
    sync::Arc,
};

use gpui::*;

use super::{ChartFill, ChartLegendPosition};
use crate::ActiveTheme as _;
use crate::style::{drop_shadow_color, theme_shadow};

pub(super) const DOT_RADIUS: Pixels = px(3.);
pub(super) const CURSOR_DOT_RADIUS: Pixels = px(4.);
const TOOLTIP_SWATCH: Pixels = px(10.);

pub(super) type Format = Rc<dyn Fn(f64) -> SharedString>;

pub(super) fn with_text_style<E: Styled>(element: E, style: treen_theme::TypeStyle) -> E {
    element
        .text_size(style.text_size())
        .font_weight(style.weight)
        .line_height(relative(style.line_height))
}

/// Reuse identical axes during layout without keeping their labels alive.
#[derive(Default)]
pub(super) struct Labels {
    text: Vec<SharedString>,
}

#[derive(Default)]
struct LastLabels(Weak<Labels>);

impl Global for LastLabels {}

impl std::ops::Deref for Labels {
    type Target = [SharedString];

    fn deref(&self) -> &Self::Target {
        &self.text
    }
}

impl Labels {
    pub(super) fn shared(text: Vec<SharedString>, cx: &mut App) -> Rc<Self> {
        if text.is_empty() {
            return Rc::default();
        }
        if let Some(previous) = cx.try_global::<LastLabels>().and_then(|last| last.0.upgrade())
            && previous.text == text
        {
            return previous;
        }
        let labels = Rc::new(Self { text });
        cx.default_global::<LastLabels>().0 = Rc::downgrade(&labels);
        labels
    }
}

pub(super) fn row_key(labels: &[SharedString], ids: &[ElementId]) -> impl Fn(usize) -> Option<ElementId> {
    move |index| {
        if !ids.is_empty() {
            return ids.get(index).cloned();
        }
        labels
            .get(index)
            .filter(|label| !label.is_empty())
            .cloned()
            .map(Into::into)
    }
}

// Limit the scan for a long label. Only its byte length is needed until layout.
const MAX_LABEL_SAMPLES: usize = 256;
// Measure small axes directly.
const DIRECT_LABELS: usize = 8;
// Per-element state handles redraws. The bounded list also covers siblings
// and axes that were unmounted long enough for GPUI to drop their state.
const RECENT_AXES: usize = 64;

#[derive(Clone)]
struct WidthKey {
    sample: u64,
    scale: u32,
    first: Arc<LineLayout>,
}

impl WidthKey {
    fn new(sample: u64, first: Arc<LineLayout>, window: &Window) -> Self {
        Self {
            sample,
            scale: window.scale_factor().to_bits(),
            first,
        }
    }
}

impl PartialEq for WidthKey {
    fn eq(&self, other: &Self) -> bool {
        self.sample == other.sample && self.scale == other.scale && Arc::ptr_eq(&self.first, &other.first)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct LabelWidths {
    pub(super) first: Pixels,
    pub(super) last: Pixels,
    pub(super) widest: Pixels,
}

#[derive(Default)]
struct AxisWidths {
    recent: VecDeque<(WidthKey, LabelWidths)>,
}

impl Global for AxisWidths {}

impl AxisWidths {
    fn get_or_measure(&mut self, key: &WidthKey, measure: impl FnOnce() -> LabelWidths) -> LabelWidths {
        let hit = self.recent.iter().position(|(cached, _)| cached == key);
        if let Some((cached, width)) = hit.and_then(|index| self.recent.remove(index)) {
            self.recent.push_front((cached, width));
            return width;
        }

        let width = measure();
        if self.recent.len() == RECENT_AXES {
            self.recent.pop_back();
        }
        self.recent.push_front((key.clone(), width));
        width
    }
}

impl Labels {
    pub(super) fn widths(&self, available: Pixels, shaper: &Shaper, window: &mut Window, cx: &mut App) -> LabelWidths {
        let Some((first, rest)) = self.split_first() else {
            return LabelWidths::default();
        };
        let (last, middle) = rest.split_last().unwrap_or((first, &[]));
        // GPUI keeps a held layout warm across remounts and replaces it when
        // fonts change. The first tick supplies both its width and the font key.
        let layout = shaper.measure(first, window.text_system());
        let left = layout.width;
        let measure = |window: &Window, interior: &[SharedString]| {
            let width = |text: &SharedString| shaper.measure(text, window.text_system()).width;
            let right = if first == last { left } else { width(last) };
            LabelWidths {
                first: left,
                last: right,
                widest: interior.iter().map(width).fold(left.max(right), Pixels::max),
            }
        };
        if self.len() <= DIRECT_LABELS {
            return measure(window, middle);
        }

        // Length only chooses a probe. Variable-width glyphs and fallback fonts
        // can make a shorter label wider, so paint checks the actual candidates.
        let step = self.len().div_ceil(MAX_LABEL_SAMPLES);
        let probe = self
            .iter()
            .step_by(step)
            .max_by_key(|s| s.len())
            .filter(|s| s.len() > first.len().max(last.len()));
        let interior: &[SharedString] = probe.map_or(&[], std::slice::from_ref);
        // A tick wider than the entire chart cannot be painted. Avoid
        // retaining its layout and source text across remounts.
        if left > available {
            return measure(window, interior);
        }
        let mut hash = DefaultHasher::new();
        (last, probe).hash(&mut hash);
        let key = WidthKey::new(hash.finish(), layout, window);
        window.with_global_id("category-width".into(), |id, window| {
            window.with_element_state(id, |previous: Option<(WidthKey, LabelWidths)>, window| {
                if let Some((cached, widths)) = previous
                    && cached == key
                {
                    return (widths, (cached, widths));
                }
                let widths = cx
                    .default_global::<AxisWidths>()
                    .get_or_measure(&key, || measure(window, interior));
                (widths, (key, widths))
            })
        })
    }
}

/// Group thousands and trim the noise of binary fractions, as shadcn's charts do with
/// `toLocaleString`: `1234.5` reads as `1,234.5` and `0.30000000000000004` as `0.3`.
pub(super) fn plain(value: f64) -> SharedString {
    // Six decimal places would erase small nonzero measurements.
    if value != 0. && value.abs() < 1e-6 {
        return format!("{value:e}").into();
    }
    let text = format!("{:.6}", value.abs());
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let mut grouped = String::with_capacity(text.len() + whole.len() / 3 + 1);
    if value < 0. && text != "0" {
        grouped.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if !fraction.is_empty() {
        grouped.push('.');
        grouped.push_str(fraction);
    }
    grouped.into()
}

/// The theme's chart colors, repeated when there are more series than colors.
pub(super) fn palette(index: usize, cx: &App) -> Hsla {
    let colors = palette_colors(cx);
    colors[index % colors.len()]
}

#[inline]
pub(super) fn palette_colors(cx: &App) -> [Hsla; 5] {
    let theme = cx.theme();
    [
        theme.chart_1,
        theme.chart_2,
        theme.chart_3,
        theme.chart_4,
        theme.chart_5,
    ]
}

#[derive(Clone, Copy)]
pub(super) enum Swatch {
    Fill(ChartFill),
    Target(Hsla),
    VerticalTarget(Hsla),
}

impl ChartFill {
    /// Reuse a chart's solid or striped key in custom content.
    pub fn swatch(self, size: impl Into<Pixels>) -> impl IntoElement {
        Swatch::Fill(self).render(super::nonnegative(size.into()))
    }

    /// Pair the theme-sized key with a label for a shared legend or a panel heading.
    pub fn legend_item(self, name: impl Into<SharedString>, cx: &App) -> Div {
        let theme = cx.theme();
        let item = Swatch::Fill(self).item(name.into(), cx).text_color(theme.foreground);
        with_text_style(item, theme.typography().small)
    }
}

impl Swatch {
    pub(super) fn item(self, name: SharedString, cx: &App) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(theme.space().s6)
            .child(self.render(theme.metrics().chart_legend_swatch))
            .child(name)
    }

    fn render(self, size: Pixels) -> SwatchElement {
        SwatchElement { mark: self, size }
    }
}

/// A legend or tooltip key occupies one layout box, including both layers of a striped fill.
struct SwatchElement {
    mark: Swatch,
    size: Pixels,
}

impl Element for SwatchElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let height = if matches!(self.mark, Swatch::Target(_)) {
            px(2.)
        } else {
            self.size
        };
        let style = Style {
            size: size(self.size.into(), height.into()),
            flex_shrink: 0.,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        mut bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let fill = match self.mark {
            Swatch::Fill(fill) => fill,
            Swatch::Target(color) => color.into(),
            Swatch::VerticalTarget(color) => {
                bounds.origin.x = bounds.center().x - px(1.);
                bounds.size.width = px(2.);
                color.into()
            }
        };
        let corners = Corners::all(px(2.)).clamp_radii_for_quad_size(bounds.size);
        fill.paint(bounds, corners, window);
    }
}

/// The active item passed to a chart's custom tooltip. The data is borrowed
/// for this render so the chart does not have to retain the host's input.
pub struct ChartTooltip<'a> {
    /// Original row index, or the node's index in first-seen order for a Sankey chart.
    pub index: usize,
    /// The category, slice or node label. Empty when no label was supplied.
    pub label: &'a str,
    /// Visible entries in display order, including any target. Never empty.
    pub rows: &'a [ChartTooltipRow],
}

/// One visible value in a chart tooltip.
pub struct ChartTooltipRow {
    /// Stable identifier of the series when one was supplied.
    pub series_id: Option<ElementId>,
    /// Key of the observation or source row. Independent layers can have different keys at one x.
    pub point_id: Option<ElementId>,
    /// Override the default tooltip's numeric text color.
    pub value_color: Option<Hsla>,
    /// Series, part, price field, or flow description.
    pub name: SharedString,
    /// The original amount before formatting.
    pub value: f64,
    /// Text shown by the default tooltip, including a part's percentage.
    pub formatted: SharedString,
    pub(super) mark: Option<Swatch>,
}

pub(super) type TooltipContent = Box<dyn FnOnce(ChartTooltip<'_>, &mut Window, &mut App) -> AnyElement>;

/// Keep the row for a single slice inline. A custom builder runs only once,
/// even when the window cannot accommodate the content's preferred size.
pub(super) enum Tooltip {
    Single(ChartTooltipRow),
    Rows(Option<SharedString>, Vec<ChartTooltipRow>),
    Custom(AnyElement),
}

impl ChartTooltip<'_> {
    /// Place a custom element using the chart's viewport-aware tooltip layout.
    /// Call during prepaint, including from a standalone plot.
    pub fn place(
        content: impl IntoElement,
        at: Point<Pixels>,
        position: super::ChartTooltipPosition,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        place_tooltip(
            Tooltip::Custom(content.into_any_element()),
            TooltipAnchor::Beside(at).position(position, area),
            cx.theme().space().s8,
            area,
            window,
            cx,
        );
    }
    pub(super) fn render(self, build: TooltipContent, window: &mut Window, cx: &mut App) -> Tooltip {
        Tooltip::Custom(build(self, window, cx))
    }
}

/// A category can have a name but no visible values. Keep its accessible
/// name even when there is nothing to show in a tooltip.
pub(super) fn active_details(
    active: Option<usize>,
    title: Option<SharedString>,
    rows: Option<Vec<ChartTooltipRow>>,
    custom: Option<TooltipContent>,
    window: &mut Window,
    cx: &mut App,
) -> (Option<String>, Option<Tooltip>) {
    let (Some(index), Some(rows)) = (active, rows) else {
        return (None, None);
    };
    let datum = window.is_a11y_active().then(|| describe(title.as_ref(), &rows));
    let tooltip = (!rows.is_empty()).then(|| match custom {
        Some(build) => ChartTooltip {
            index,
            label: title.as_deref().unwrap_or_default(),
            rows: &rows,
        }
        .render(build, window, cx),
        None => Tooltip::Rows(title, rows),
    });
    (datum, tooltip)
}

fn describe(title: Option<&SharedString>, rows: &[ChartTooltipRow]) -> String {
    let values = rows
        .iter()
        .map(|row| format!("{} {}", row.name, row.formatted))
        .collect::<Vec<_>>()
        .join(", ");
    match title {
        Some(title) if values.is_empty() => title.to_string(),
        Some(title) => format!("{title}: {values}"),
        None => values,
    }
}

fn tooltip_panel(min_width: Pixels, limit: Option<Size<Pixels>>, cx: &App) -> Div {
    let theme = cx.theme();
    let space = theme.space();
    let panel = with_text_style(div(), theme.typography().small)
        .flex()
        .px(space.s10)
        .py(space.s6)
        .rounded(theme.radius().r8)
        .border_1()
        .border_color(theme.border.opacity(0.5))
        .bg(theme.background)
        .text_color(theme.muted_foreground)
        .whitespace_nowrap()
        .shadow_lg();
    let panel = theme_shadow(panel, drop_shadow_color(theme));
    match limit {
        Some(size) => panel
            .min_w(min_width.min(size.width))
            .max_w(size.width)
            .max_h(size.height)
            .overflow_hidden(),
        None => panel.min_w(min_width),
    }
}

impl ChartTooltipRow {
    fn render(&self, line: Div, truncate: bool, cx: &App) -> Div {
        let theme = cx.theme();
        let space = theme.space();
        // Let the name yield space before the numeric value.
        let line = line
            .items_center()
            .flex_none()
            .gap(space.s8)
            .children(self.mark.map(|mark| mark.render(TOOLTIP_SWATCH)));
        let line = if truncate {
            line.child(div().min_w_0().truncate().child(self.name.clone()))
        } else {
            line.child(self.name.clone())
        };
        line.child(
            div()
                .flex()
                .flex_none()
                .ml_auto()
                .pl(space.s16)
                .text_color(self.value_color.unwrap_or(theme.foreground))
                .font_weight(FontWeight::MEDIUM)
                .child(self.formatted.clone()),
        )
    }
}

impl Tooltip {
    fn layout(self, window: &mut Window, cx: &mut App) -> (AnyElement, Size<Pixels>) {
        let viewport = window.viewport_size();
        let min_width = rems(8.).to_pixels(window.rem_size());
        let mut measure = |panel: Div, cx: &mut App| {
            let mut element = panel.into_any_element();
            let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
            (element, size)
        };
        let (title, rows) = match self {
            Self::Single(ref row) => (None, std::slice::from_ref(row)),
            Self::Rows(ref title, ref rows) => (title.as_ref(), rows.as_slice()),
            Self::Custom(content) => {
                return measure(
                    tooltip_panel(min_width, Some(viewport), cx).flex_col().child(content),
                    cx,
                );
            }
        };
        let panel = |limit: Option<Size<Pixels>>, cx: &App| {
            let panel = tooltip_panel(min_width, limit, cx);
            let truncate = limit.is_some();
            if let (None, [row]) = (title, rows) {
                return row.render(panel, truncate, cx);
            }
            panel
                .flex_col()
                .gap(cx.theme().space().s6)
                .children(title.map(|title| {
                    let heading = div()
                        .flex_none()
                        .text_color(cx.theme().foreground)
                        .font_weight(FontWeight::MEDIUM);
                    let heading = if truncate { heading.truncate() } else { heading };
                    heading.child(title.clone())
                }))
                .children(rows.iter().map(|row| row.render(div().flex(), truncate, cx)))
        };
        // GPUI's ellipsis layout creates a character-width cache. Reserve it
        // for content that actually overflows the window.
        let (tip, size) = measure(panel(None, cx), cx);
        if size.width > viewport.width || size.height > viewport.height {
            measure(panel(Some(viewport), cx), cx)
        } else {
            (tip, size)
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct LegendLayout {
    pub(super) position: ChartLegendPosition,
    pub(super) align: Option<JustifyContent>,
}

pub(super) struct Legend {
    pub(super) position: ChartLegendPosition,
    pub(super) body: Div,
}

pub(super) fn legend(
    entries: impl IntoIterator<Item = (SharedString, Swatch)>,
    layout: LegendLayout,
    cx: &App,
) -> Legend {
    let theme = cx.theme();
    let space = theme.space();
    let mut body = div()
        .flex_none()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap_x(space.s16)
        .gap_y(space.s4)
        .text_color(theme.foreground)
        .children(entries.into_iter().map(|(name, mark)| mark.item(name, cx)));
    if layout.position == ChartLegendPosition::Right {
        body = body.flex_col().max_w(relative(0.5));
    }
    if let Some(align) = layout.align {
        body.style().justify_content = Some(align);
    }
    Legend {
        position: layout.position,
        body,
    }
}

/// Leave at least half the chart for the plot. Check the cheapest possible
/// layout first, before building a text element for every shade of a ramp.
pub(super) fn auto_legend(
    bounds: &mut Bounds<Pixels>,
    line_height: Pixels,
    entries: impl FnOnce(usize) -> Option<Vec<(SharedString, Swatch)>>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let space = cx.theme().space();
    let gap = space.s12;
    let budget = bounds.size.height / 2. - gap;
    let swatch = cx.theme().metrics().chart_legend_swatch;
    let columns = ((bounds.size.width + space.s16) / (swatch + space.s6 + space.s16)) as usize;
    let rows = ((budget + space.s4) / (line_height.max(swatch) + space.s4)) as usize;
    let items = entries(rows.saturating_mul(columns))?;
    if items.len() < 2 {
        return None;
    }
    let mut key = legend(items, LegendLayout::default(), cx)
        .body
        .w(bounds.size.width)
        .into_any_element();
    let height = key.layout_as_root(AvailableSpace::min_size(), window, cx).height;
    if height > budget {
        return None;
    }
    key.prepaint_at(point(bounds.left(), bounds.bottom() - height), window, cx);
    bounds.size.height -= height + gap;
    Some(key)
}

/// Shape single lines in the text style inherited from the chart's root.
#[derive(Clone)]
pub(super) struct Shaper {
    style: TextStyle,
    font_size: Pixels,
    pub(super) line_height: Pixels,
}

impl Shaper {
    pub(super) fn new(window: &Window) -> Self {
        let style = window.text_style();
        let rem = window.rem_size();
        Self {
            font_size: style.font_size.to_pixels(rem),
            line_height: style.line_height_in_pixels(rem),
            style,
        }
    }

    /// Use `color` instead of the inherited text color, for labels drawn over the chart's fills.
    pub(super) fn colored(mut self, color: Hsla) -> Self {
        self.style.color = color;
        self
    }

    pub(super) fn height_at(&self, size: Option<Pixels>) -> Pixels {
        size.map_or(self.line_height, |px_size| {
            self.line_height * (px_size / self.font_size.max(px(1.)))
        })
    }

    pub(super) fn sized(mut self, size: Option<Pixels>) -> Self {
        self.line_height = self.height_at(size);
        self.font_size = size.unwrap_or(self.font_size);
        self
    }

    fn single_line(text: &SharedString) -> SharedString {
        // The plot reserves a single line, even for labels supplied by a formatter.
        if text.contains(['\r', '\n']) {
            text.replace("\r\n", " ").replace(['\r', '\n'], " ").into()
        } else {
            text.clone()
        }
    }

    /// Measuring a label needs no paint decorations.
    pub(super) fn measure(&self, text: &SharedString, system: &WindowTextSystem) -> Arc<LineLayout> {
        let text = Self::single_line(text);
        let run = self.style.to_run(text.len());
        system.layout_line(text, self.font_size, &[run], None)
    }

    /// Keep long category names inside their gutter, including multi-byte graphemes.
    pub(super) fn fit(&self, text: &SharedString, limit: Pixels, window: &Window, cx: &App) -> Option<Arc<LineLayout>> {
        if limit <= px(0.) {
            return None;
        }
        let line = self.measure(text, window.text_system());
        if line.width <= limit {
            return Some(line);
        }
        let text = Self::single_line(text);
        let run = self.style.to_run(text.len());
        let (short, runs) = cx
            .text_system()
            .line_wrapper(run.font.clone(), self.font_size)
            .truncate_line(text, limit, "…", std::slice::from_ref(&run), TruncateFrom::End);
        let line = window.text_system().layout_line(short, self.font_size, &runs, None);
        (line.width <= limit).then_some(line)
    }

    pub(super) fn paint(&self, line: &LineLayout, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        self.paint_colored(line, origin, self.style.color, window, cx);
    }

    pub(super) fn paint_colored(
        &self,
        line: &LineLayout,
        origin: Point<Pixels>,
        color: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Chart labels have one style. Paint the measured layout directly.
        let decoration = DecorationRun {
            len: line.len as u32,
            color,
            background_color: self.style.background_color,
            underline: self.style.underline,
            strikethrough: self.style.strikethrough,
        };
        line.paint(
            origin,
            self.line_height,
            TextAlign::Left,
            None,
            &[decoration],
            window,
            cx,
        )
        .ok();
    }
}

pub(super) enum TooltipAnchor {
    Beside(Point<Pixels>),
    Above(Pixels),
    Below(Pixels),
    Left(Point<Pixels>),
}

impl TooltipAnchor {
    pub(super) fn position(self, position: super::ChartTooltipPosition, bounds: Bounds<Pixels>) -> Self {
        use super::ChartTooltipPosition as Position;
        let point = match self {
            Self::Above(x) | Self::Below(x) => point(x, bounds.top()),
            Self::Left(point) | Self::Beside(point) => point,
        };
        match position {
            Position::Auto => self,
            Position::Above => Self::Above(point.x),
            Position::Below => Self::Below(point.x),
            Position::Left => Self::Left(point),
            Position::Beside | Position::Right => Self::Beside(point),
        }
    }
}

/// Clip the anchor to the visible part of a scrolled chart and keep the panel in the window.
pub(super) fn place_tooltip(
    tooltip: Tooltip,
    anchor: TooltipAnchor,
    offset: Pixels,
    area: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let visible = window.content_mask().bounds.intersect(&area);
    let x = match anchor {
        TooltipAnchor::Beside(point) | TooltipAnchor::Left(point) => point.x,
        TooltipAnchor::Above(x) | TooltipAnchor::Below(x) => x,
    };
    if visible.size.height <= px(0.) || x < visible.left() || x > visible.right() {
        return;
    }
    let (tooltip, size) = tooltip.layout(window, cx);
    let viewport = window.viewport_size();
    let (x, y) = match anchor {
        TooltipAnchor::Beside(point) | TooltipAnchor::Left(point) => {
            let prefer_left = matches!(anchor, TooltipAnchor::Left(_)) && x >= offset + size.width;
            let left = if !prefer_left && x + offset + size.width <= viewport.width {
                x + offset
            } else {
                x - offset - size.width
            };
            (left, point.y.max(visible.top()))
        }
        TooltipAnchor::Above(_) | TooltipAnchor::Below(_) => {
            // A tooltip to the side of a horizontal segment would cover the rest of its track.
            let above = visible.top() - size.height - offset;
            let prefer_below =
                matches!(anchor, TooltipAnchor::Below(_)) && visible.bottom() + offset + size.height <= viewport.height;
            let top = if !prefer_below && above >= px(0.) {
                above
            } else {
                visible.bottom() + offset
            };
            (x - size.width / 2., top)
        }
    };
    let left = x.min(viewport.width - size.width).max(px(0.));
    let top = y.min(viewport.height - size.height).max(px(0.));
    window.defer_draw(tooltip, point(left, top), 1, None);
}

pub(super) fn paint_dot(center: Point<Pixels>, radius: Pixels, color: Hsla, ring: Option<Hsla>, window: &mut Window) {
    let bounds = Bounds::centered_at(center, size(radius * 2., radius * 2.));
    let border = if ring.is_some() { px(2.) } else { px(0.) };
    window.paint_quad(quad(
        bounds,
        radius,
        color,
        border,
        ring.unwrap_or(color),
        BorderStyle::default(),
    ));
}

/// Reuse path outlines in paint order, as in GPUI Kit's plots. GPUI still bins
/// the curves into device-pixel tiles when a path is submitted for painting.
pub struct PathCache {
    slots: Option<Vec<(u64, Option<Path>)>>,
    next: usize,
}

/// Static marks never read or write GPUI path state, even under a named parent.
#[derive(Clone, Copy)]
pub enum PathScope<'a> {
    /// No state retained across frames.
    Static,
    /// Per-plot outline slots keyed by GPUI.
    Mounted(Option<&'a GlobalElementId>),
}

impl PathScope<'_> {
    /// Open one path cache for the frame. Use the same draw order on subsequent frames.
    pub fn with(self, window: &mut Window, paint: impl FnOnce(&mut PathCache, &mut Window)) {
        match self {
            Self::Static => paint(&mut PathCache { slots: None, next: 0 }, window),
            Self::Mounted(id) => PathCache::with(id, window, paint),
        }
    }
}

impl PathCache {
    /// A plot that owns the root can use its ID directly. Anonymous plots
    /// need a child ID within the surrounding chart.
    pub(super) fn with(id: Option<&GlobalElementId>, window: &mut Window, paint: impl FnOnce(&mut Self, &mut Window)) {
        let run = |id: &GlobalElementId, window: &mut Window| {
            window.with_element_state(id, |slots, window| {
                // GPUI gives us the previous slots only if this element actually
                // painted. An empty vector marks a first paint without outlines.
                let mut cache = Self { slots, next: 0 };
                paint(&mut cache, window);
                let mut slots = cache.slots.unwrap_or_default();
                slots.truncate(cache.next);
                ((), slots)
            });
        };
        if let Some(id) = id {
            run(id, window);
        } else {
            window.with_global_id("chart-paths".into(), run);
        }
    }

    /// Retain the first outline when retracing on pointer entry would be expensive.
    pub fn retain_outlines(&mut self) {
        self.slots.get_or_insert_with(Vec::new);
    }

    /// Reserve a known path count when the cache starts keeping outlines,
    /// then let the vector grow normally for streaming data.
    pub fn reserve(&mut self, count: usize) {
        if let Some(slots) = &mut self.slots
            && slots.capacity() == 0
        {
            slots.reserve_exact(count);
        }
    }

    /// Rebuild only when the shape parameters or its input values change.
    pub fn paint(
        &mut self,
        tag: impl Hash,
        numbers: impl IntoIterator<Item = impl Hash>,
        fill: impl Into<ChartFill>,
        window: &mut Window,
        build: impl FnOnce() -> Option<Path>,
    ) {
        if let Some(path) = self.get(tag, numbers, build) {
            let fill = fill.into();
            if let Some(pattern) = fill.pattern() {
                window.paint_path(path.clone(), fill.background);
                window.paint_path(path, pattern);
            } else {
                window.paint_path(path, fill.base());
            }
        }
    }

    fn get(
        &mut self,
        tag: impl Hash,
        numbers: impl IntoIterator<Item = impl Hash>,
        build: impl FnOnce() -> Option<Path>,
    ) -> Option<Path> {
        // On a first paint without retention, skip hashing the inputs entirely.
        let Some(slots) = &mut self.slots else {
            return build();
        };
        let mut hasher = DefaultHasher::new();
        tag.hash(&mut hasher);
        for number in numbers {
            number.hash(&mut hasher);
        }
        let key = hasher.finish();
        if slots.len() <= self.next {
            slots.push((0, None));
        }
        let slot = &mut slots[self.next];
        self.next += 1;
        if slot.0 != key || slot.1.is_none() {
            *slot = (key, build());
        }
        slot.1.clone()
    }
}

/// The coordinates of points, flattened for [`PathCache::paint`].
pub(super) fn coordinates(points: &[Point<Pixels>]) -> impl Iterator<Item = Pixels> + '_ {
    points.iter().flat_map(|at| [at.x, at.y])
}

#[cfg(test)]
mod tests {
    use super::{AxisWidths, LabelWidths, RECENT_AXES, Shaper, WidthKey};
    use crate::tests::themed_app;
    use gpui::{Empty, Window, px};

    fn key(window: &Window, sample: u64) -> WidthKey {
        let first = Shaper::new(window).measure(&"Jan".into(), window.text_system());
        WidthKey::new(sample, first, window)
    }

    fn measured(width: f32) -> LabelWidths {
        LabelWidths {
            first: px(width),
            last: px(width),
            widest: px(width),
        }
    }

    #[test]
    fn interactive_lines_keep_each_run_on_first_paint() {
        use super::PathCache;
        use crate::LineChart;
        use gpui::{Context, IntoElement, ParentElement, Render, RenderOnce, Styled, canvas, div};
        use std::{cell::Cell, rc::Rc};

        struct Plot {
            interactive: bool,
            retained: Rc<Cell<Option<usize>>>,
        }

        impl Render for Plot {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let line = LineChart::new("line", [1., 2., f64::NAN, 3., 4.])
                    .series("Value", |n| *n)
                    .interactive(self.interactive)
                    .render(window, cx);
                // A sibling canvas can inspect the line's state in the same paint pass.
                let retained = self.retained.clone();
                let check = canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        if retained.get().is_some() {
                            return;
                        }
                        window.with_global_id("line".into(), |id, window| {
                            PathCache::with(Some(id), window, |cache, _| {
                                let paths = cache.slots.as_ref().expect("line was painted");
                                retained.set(Some(paths.iter().filter(|(_, path)| path.is_some()).count()));
                            });
                        });
                    },
                );
                div().child(line).child(check.absolute().size_full())
            }
        }

        for interactive in [true, false] {
            let mut app = themed_app();
            let retained = Rc::new(Cell::new(None));
            let (_, cx) = app.add_window_view(|_, _| Plot {
                interactive,
                retained: retained.clone(),
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(retained.get(), Some(if interactive { 2 } else { 0 }));
        }
    }

    #[test]
    fn widths_survive_empty_frames_but_not_scale_or_font_changes() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Empty);
        let mut widths = AxisWidths::default();
        cx.update(|window, cx| {
            widths.get_or_measure(&key(window, 1), || measured(10.));
            for _ in 0..3 {
                window.refresh();
                window.draw(cx).clear(cx);
            }
            let same = key(window, 1);
            assert_eq!(widths.get_or_measure(&same, || unreachable!()), measured(10.));
            let resized = WidthKey {
                scale: (window.scale_factor() * 2.).to_bits(),
                ..same
            };
            assert_eq!(widths.get_or_measure(&resized, || measured(11.)), measured(11.));
            window.text_system().add_fonts(Vec::new()).unwrap();
            assert_eq!(widths.get_or_measure(&key(window, 1), || measured(12.)), measured(12.));
        });
    }

    #[test]
    fn remounts_keep_recent_widths_within_the_limit() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Empty);
        cx.update(|window, _| {
            let mut widths = AxisWidths::default();
            for i in 0..RECENT_AXES {
                widths.get_or_measure(&key(window, i as u64), || measured(10.));
            }
            widths.get_or_measure(&key(window, 0), || unreachable!());
            widths.get_or_measure(&key(window, RECENT_AXES as u64), || measured(20.));
            assert_eq!(widths.recent.len(), RECENT_AXES);
            assert_eq!(widths.get_or_measure(&key(window, 0), || unreachable!()), measured(10.));
            assert_eq!(widths.get_or_measure(&key(window, 1), || measured(30.)), measured(30.));
        });
    }
}
