//! A flow diagram: nodes in columns joined by bands as thick as the amount that flows.

use std::{cell::Cell, collections::HashMap, rc::Rc};

use gpui::*;
use treen_base::chart::{Sankey, SankeyGraph, SankeyOptions};

use super::parts::{
    ChartTooltipRow, Format, Shaper, Swatch, TooltipAnchor, active_details, palette, place_tooltip, plain,
};
use crate::{ActiveTheme as _, tr};

#[derive(Clone, PartialEq)]
pub(super) struct Link {
    pub(super) source: SharedString,
    pub(super) target: SharedString,
    pub(super) value: f64,
}

impl Link {
    pub(super) fn empty() -> Self {
        Self {
            source: SharedString::default(),
            target: SharedString::default(),
            value: f64::NAN,
        }
    }

    fn is_valid(&self) -> bool {
        self.value.is_finite()
            && self.value > 0.
            && self.source != self.target
            && !self.source.trim().is_empty()
            && !self.target.trim().is_empty()
    }
}

/// A single line of text in [custom node labels](super::SankeyChart::node_labels).
#[derive(Clone)]
pub struct SankeyLabel {
    text: SharedString,
    color: Option<Hsla>,
    size: Option<Pixels>,
}

impl SankeyLabel {
    /// Inherit the chart's text size and foreground.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            color: None,
            size: None,
        }
    }

    /// Override the foreground for this line.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Override the font size in logical pixels, preserving the line-height ratio.
    pub fn font_size(mut self, size: impl Into<Pixels>) -> Self {
        let size = super::nonnegative(size.into());
        self.size = (size > px(0.)).then_some(size);
        self
    }
}

type NodeLines = Box<dyn Fn(&str, f64) -> Vec<SankeyLabel>>;
type NodeLabel = Box<dyn Fn(&str) -> SharedString>;

type NodeColor = Box<dyn Fn(&str) -> Hsla>;
pub(super) struct Design {
    pub(super) layout: SankeyOptions,
    pub(super) lines: Option<NodeLines>,
    pub(super) node_color: Option<NodeColor>,
    pub(super) radius: Pixels,
    pub(super) gap: Option<Pixels>,
    pub(super) min_width: Pixels,
    pub(super) opacity: f32,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            layout: Default::default(),
            node_color: None,
            lines: None,
            radius: px(2.),
            gap: None,
            min_width: px(1.),
            opacity: 0.35,
        }
    }
}
pub(super) struct Flow {
    pub(super) design: Design,
    pub(super) node_label: Option<NodeLabel>,
    pub(super) id: Option<ElementId>,
    pub(super) activate: Option<super::Activate>,
    pub(super) name: Option<SharedString>,
    pub(super) links: Vec<Link>,
    pub(super) node_width: Pixels,
    pub(super) node_gap: Option<Pixels>,
    pub(super) options: super::common::Features,
    pub(super) tooltip_position: super::ChartTooltipPosition,
    pub(super) interaction: super::common::Interaction,
    pub(super) appear: bool,
    pub(super) format: Option<Format>,
    pub(super) tooltip: Option<super::parts::TooltipContent>,
    pub(super) style: StyleRefinement,
}

struct FlowCache {
    options: SankeyOptions,
    input: Vec<Link>,
    ids: Vec<SharedString>,
    graph: SankeyGraph,
    // The plot applies horizontal positions and the origin on each frame.
    layout: Cell<Option<(Pixels, Pixels, Rc<Sankey>)>>,
}

impl FlowCache {
    fn new(input: Vec<Link>, options: SankeyOptions) -> Self {
        let mut ids = Vec::new();
        // The lookup only lives while we index the input links.
        let mut indices = HashMap::<&SharedString, usize>::new();
        let mut node = |name| {
            *indices.entry(name).or_insert_with(|| {
                ids.push(name.clone());
                ids.len() - 1
            })
        };
        let links: Vec<_> = input
            .iter()
            .map(|link| (node(&link.source), node(&link.target), link.value))
            .collect();
        let graph = SankeyGraph::with_options(ids.len(), &links, options);
        Self {
            input,
            options,
            ids,
            graph,
            layout: Cell::default(),
        }
    }

    fn for_chart(id: &ElementId, input: Vec<Link>, options: SankeyOptions, window: &mut Window) -> Rc<Self> {
        // Keep the first topology and node layout for pointer entry. Matching
        // by input and options also invalidates a reused ID after data changes.
        window.with_global_id((id.clone(), "flow").into(), |id, window| {
            window.with_element_state(id, |previous: Option<Rc<Self>>, _| {
                let cache = previous
                    .filter(|cache| cache.options == options && cache.input == input)
                    .unwrap_or_else(|| Rc::new(Self::new(input, options)));
                (cache.clone(), cache)
            })
        })
    }

    fn layout(&self, height: Pixels, gap: Pixels) -> Rc<Sankey> {
        let layout = match self.layout.take() {
            Some((h, g, layout)) if (h, g) == (height, gap) => layout,
            _ => Rc::new(self.graph.layout(height.into(), gap.into())),
        };
        self.layout.set(Some((height, gap, layout.clone())));
        layout
    }
}

impl Flow {
    pub(super) fn render(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(state) = self.options.placeholder(self.id.as_ref(), false, &self.style, cx) {
            return state;
        }
        // Reject invalid rows before assigning node indices. A later cycle rejection
        // cannot orphan a node because both ends are already connected.
        self.links.retain(Link::is_valid);
        if let Some(id) = &mut self.id {
            self.options.reserve(id, self.interaction, window, cx);
        }
        if self.options.animated()
            && let Some(id) = &self.id
        {
            let mut amounts: Vec<_> = self.links.iter().map(|link| link.value).collect();
            let keys: Vec<_> = self
                .links
                .iter()
                .map(|link| ElementId::from((ElementId::from(link.source.clone()), link.target.clone())))
                .collect();
            super::update::animate(id, "links", &mut amounts, &keys, window, cx);
            for (link, value) in self.links.iter_mut().zip(amounts) {
                link.value = value;
            }
        }
        let cache = match &self.id {
            Some(id) => FlowCache::for_chart(id, self.links, self.design.layout, window),
            None => Rc::new(FlowCache::new(self.links, self.design.layout)),
        };
        // Labels can change independently of the cached topology, for example
        // when the host switches languages. Only IDs participate in navigation.
        let labels = self
            .node_label
            .map(|label| cache.ids.iter().map(|id| label(id)).collect::<Vec<_>>());
        let colors = self
            .design
            .node_color
            .as_ref()
            .map(|f| cache.ids.iter().map(|id| f(id)).collect::<Vec<_>>());
        let names = labels.as_deref().unwrap_or(&cache.ids);

        if let Some(state) = self
            .options
            .placeholder(self.id.as_ref(), names.is_empty(), &self.style, cx)
        {
            return state;
        }
        let keys = if self.activate.is_some() || self.options.selection() {
            cache.ids.iter().cloned().map(ElementId::from).collect()
        } else {
            Vec::new()
        };
        let mut chart = self.id.map(|id| {
            self.options.root(
                (id, self.name.take()),
                Axis::Horizontal,
                super::common::Rows {
                    interaction: self.interaction,
                    len: names.len(),
                    keys: &keys,
                    labels: &cache.ids,
                    indices: &[],
                },
                window,
                cx,
            )
        });
        let active = chart.as_ref().and_then(|c| c.active);
        let rows = active.map(|index| {
            let format = self.format.as_deref().unwrap_or(&plain);
            let row = |key, other: usize, value: f64| {
                let mut row = ChartTooltipRow {
                    point_id: Some(cache.ids[index].clone().into()),
                    series_id: Some(cache.ids[other].clone().into()),
                    value_color: None,
                    mark: Some(Swatch::Fill(
                        colors.as_ref().map_or_else(|| palette(other, cx), |v| v[other]).into(),
                    )),
                    name: tr(key).replace("{name}", &names[other]).into(),
                    value,
                    formatted: format(value),
                };
                self.options.edit_value(index, &mut row);
                row
            };
            let graph = &cache.graph;
            graph
                .incoming(index)
                .map(|(other, value)| row("chart.incoming", other, value))
                .chain(
                    graph
                        .outgoing(index)
                        .map(|(other, value)| row("chart.outgoing", other, value)),
                )
                .collect::<Vec<_>>()
        });
        let title = active.and_then(|index| names.get(index).cloned());
        let (datum, tooltip) = active_details(active, title, rows, self.tooltip, window, cx);

        let progress = chart.as_ref().map_or(1., |c| {
            super::element::entrance(
                c,
                self.appear && !names.is_empty(),
                self.options.appear_key(),
                window,
                cx,
            )
        });
        let theme = cx.theme();
        let interactive = chart.is_some() && self.interaction.enabled && !names.is_empty();
        let activation =
            super::element::Activation::bind(chart.as_mut().filter(|_| interactive), self.activate, keys, Vec::new());
        let plot = FlowPlot {
            activation,
            tooltip_position: self.tooltip_position,
            progress,
            node_width: self.node_width.max(px(1.)),
            node_gap: self.node_gap.unwrap_or(theme.space().s12),
            lines: self.design.lines,
            gap: self.design.gap.unwrap_or(theme.space().s8),
            colors,
            opacity: self.design.opacity,
            radius: self.design.radius,
            min_width: self.design.min_width,
            text: theme.foreground,
            active,
            tooltip,
            labels,
            cache,
        };
        let Some(chart) = chart else {
            return super::element::render_static(self.name, &self.style, plot, None, cx);
        };
        super::element::render(chart, &self.style, plot, interactive, None, datum, cx)
    }
}

struct FlowPlot {
    lines: Option<NodeLines>,
    colors: Option<Vec<Hsla>>,
    opacity: f32,
    radius: Pixels,
    min_width: Pixels,
    activation: Option<super::element::Activation>,
    tooltip_position: super::ChartTooltipPosition,
    progress: f32,
    labels: Option<Vec<SharedString>>,
    cache: Rc<FlowCache>,
    node_width: Pixels,
    node_gap: Pixels,
    gap: Pixels,
    /// Node names sit on the bands, so they use the foreground color to stay readable.
    text: Hsla,
    active: Option<usize>,
    tooltip: Option<super::parts::Tooltip>,
}

struct FlowLayout {
    layout: Rc<Sankey>,
    /// The rectangle of each node.
    nodes: Vec<Bounds<Pixels>>,
    shaper: Shaper,
}

fn ribbon_path(from: Point<Pixels>, to: Point<Pixels>, half_width: Pixels) -> Option<Path> {
    // GPUI renders quadratic segments. These two meet with the same tangent
    // at the midpoint and join the nodes horizontally.
    fn edge(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>) {
        let mid = (from + to) / 2.;
        path.curve_to(mid, point((from.x + mid.x) / 2., from.y));
        path.curve_to(to, point((mid.x + to.x) / 2., to.y));
    }

    let offset = point(px(0.), half_width);
    let mut band = PathBuilder::fill();
    band.move_to(from - offset);
    edge(&mut band, from - offset, to - offset);
    band.line_to(to + offset);
    edge(&mut band, to + offset, from + offset);
    band.close();
    band.build().ok()
}

impl super::element::Plot for FlowPlot {
    type Layout = FlowLayout;
    fn actionable(&self) -> bool {
        self.activation.is_some()
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> FlowLayout {
        let layout = self.cache.layout(bounds.size.height, self.node_gap);
        // Leave room for a band between consecutive columns even in narrow cards.
        let columns = layout.columns.max(1) as f32;
        let width = self.node_width.min(bounds.size.width / (columns * 2. - 1.));
        let stride = (bounds.size.width - width) / (columns - 1.).max(1.);
        let nodes: Vec<Bounds<Pixels>> = layout
            .nodes
            .iter()
            .map(|node| {
                let origin = point(bounds.left() + stride * node.column as f32, bounds.top() + px(node.top));
                Bounds::new(origin, size(width, px(node.height)))
            })
            .collect();
        if let (Some(tooltip), Some(node)) = (self.tooltip.take(), self.active.and_then(|i| nodes.get(i))) {
            let anchor = point(node.right(), node.top());
            place_tooltip(
                tooltip,
                TooltipAnchor::Beside(anchor).position(self.tooltip_position, bounds),
                self.gap,
                bounds,
                window,
                cx,
            );
        }
        FlowLayout {
            shaper: Shaper::new(window).colored(self.text),
            layout,
            nodes,
        }
    }

    fn paint(
        &mut self,
        frame: &mut Self::Layout,
        paths: crate::chart::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static {
        let top = bounds.top();
        let nodes = std::mem::take(&mut frame.nodes);
        let layout = &frame.layout;
        let color = |i| self.colors.as_ref().map_or_else(|| palette(i, cx), |v| v[i]);
        let shaper = &frame.shaper;
        paths.with(window, |cache, window| {
            if self.progress == 1. && Rc::strong_count(&self.cache) > 1 {
                cache.retain_outlines();
            }
            cache.reserve(layout.links.len());
            for link in &layout.links {
                let (source, target) = (nodes[link.source], nodes[link.target]);
                // With a cursor, only the bands of the active node keep their weight.
                let opacity = (self.opacity / 0.35
                    * match self.active {
                        Some(active) if active == link.source || active == link.target => 0.55,
                        Some(_) => 0.12,
                        None => 0.35,
                    })
                .min(1.);
                let from = point(source.right(), top + px(link.source_y));
                let to = point(target.left(), top + px(link.target_y));
                let half = px(link.width).max(self.min_width) / 2.;
                let color = color(link.source).opacity(opacity * self.progress);
                cache.paint(half, [from, to], color, window, || ribbon_path(from, to, half));
            }
        });
        // Nodes occupy disjoint rectangles. Paint them in one GPUI layer,
        // then put their labels above the entire diagram.
        let visible = nodes
            .iter()
            .zip(&layout.nodes)
            .enumerate()
            .filter(|(_, (_, node))| node.height > 0.);
        window.paint_layer(|window| {
            for (index, (bounds, _)) in visible.clone() {
                window.paint_quad(quad(
                    *bounds,
                    self.radius.min(bounds.size.width / 2.).min(bounds.size.height / 2.),
                    color(index).opacity(self.progress),
                    px(0.),
                    transparent_black(),
                    BorderStyle::default(),
                ));
            }
        });
        let names = self.labels.as_deref().unwrap_or(&self.cache.ids);
        let last = layout.columns.saturating_sub(1);
        for (index, (bounds, node)) in visible {
            // Name each node on the side that faces the rest of the diagram.
            let mut draw = |shaper: &Shaper, text: &SharedString, y: Pixels| {
                let line = shaper.measure(text, window.text_system());
                let x = if node.column == last && last > 0 {
                    bounds.left() - self.gap - line.width
                } else {
                    bounds.right() + self.gap
                };
                shaper.paint(&line, point(x, y), window, cx);
            };
            if let Some(lines) = &self.lines {
                let lines = lines(&self.cache.ids[index], node.value);
                let height = lines.iter().map(|line| shaper.height_at(line.size)).sum::<Pixels>();
                let mut y = bounds.center().y - height / 2.;
                for line in lines {
                    let style = shaper.clone().colored(line.color.unwrap_or(self.text)).sized(line.size);
                    draw(&style, &line.text, y);
                    y += style.line_height;
                }
            } else {
                draw(shaper, &names[index], bounds.center().y - shaper.line_height / 2.);
            }
        }
        let reach = self.gap / 2.;
        let hit = move |at: Point<Pixels>| nodes.iter().position(|node| node.dilate(reach).contains(&at));
        if let Some(activation) = &self.activation {
            let click = hit.clone();
            activation.hit_test(move |at| click(at).map(|i| (i, None)));
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::{FlowCache, Link};
    use gpui::px;
    use std::rc::Rc;

    #[test]
    fn layout_cache_depends_on_height_and_gap() {
        let from_a = |target: &'static str, value| Link {
            source: "A".into(),
            target: target.into(),
            value,
        };
        let cache = FlowCache::new(vec![from_a("B", 2.), from_a("C", 3.)], Default::default());
        let first = cache.layout(px(100.), px(4.));
        assert!(Rc::ptr_eq(&first, &cache.layout(px(100.), px(4.))));
        let taller = cache.layout(px(200.), px(4.));
        assert_eq!(taller.nodes[0].height, 196.);
        let wider_gap = cache.layout(px(200.), px(8.));
        assert_eq!(wider_gap.nodes[0].height, 192.);
        assert_eq!(first.nodes[0].height, 96.);
    }
}
