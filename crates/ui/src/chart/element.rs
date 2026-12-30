//! Shared GPUI element for chart layout, painting and pointer dispatch.

use std::{cell::RefCell, rc::Rc};

use gpui::*;
use treen_base::chart::{ChartCursor, ChartMount, ChartRoot, chart_datum};

use super::{
    ChartActivation,
    common::{Features, Interaction, Rows},
};
use crate::ActiveTheme as _;

/// Sample once per chart, independent of the plot's layout and path caches.
/// A pointer or keyboard selection finishes the entrance so the tooltip
/// always points at the final geometry. Transition also honors reduced motion.
pub(super) fn entrance(
    chart: &ChartRoot,
    enabled: bool,
    key: Option<&ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    if !enabled {
        return 1.;
    }
    let motion = cx.theme().motion_tokens();
    let duration = if chart.active.is_some() {
        std::time::Duration::ZERO
    } else {
        motion.duration_enter
    };
    let id = Element::id(&chart.root).expect("chart roots are keyed");
    let easing = motion.easing_out;
    let run = |w: &mut Window| {
        treen_base::Transition::new(duration)
            .with_easing(easing)
            .visibility((id, "appear"), true, |duration, _| duration, w, cx)
            .0
            .clamp(0., 1.)
    };
    match key {
        Some(key) => window.with_global_id(key.clone(), |_, w| run(w)),
        None => run(window),
    }
}

/// A pointer hit in display order, optionally identifying a particular series.
pub type ChartHitTest = Rc<dyn Fn(Point<Pixels>) -> Option<(usize, Option<usize>)>>;

/// Installed only on actionable charts. The GPUI click listener is built before layout,
/// so paint supplies the hit test using the same coordinates as the visible marks.
#[derive(Clone, Default)]
pub(super) struct Activation(Rc<RefCell<Option<ChartHitTest>>>);

impl Activation {
    pub(super) fn bind(
        chart: Option<&mut ChartRoot>,
        handler: Option<super::Activate>,
        keys: Vec<ElementId>,
        indices: Vec<usize>,
    ) -> Option<Self> {
        let chart = chart?;
        let handler = handler?;
        let current = chart.active;
        let map = Self::default();
        let hit = map.clone();
        chart.root.interactivity().on_click(move |event, window, cx| {
            let item = match event {
                ClickEvent::Keyboard(_) => current.map(|row| (row, None)),
                _ => hit.0.borrow().as_ref().and_then(|test| test(event.position())),
            };
            if let Some((row, series)) = item {
                let activation = super::ChartActivation {
                    index: indices.get(row).copied().unwrap_or(row),
                    row_id: keys.get(row).cloned(),
                    series,
                    series_id: None,
                };
                handler(&activation, window, cx);
                cx.stop_propagation();
            }
        });
        Some(map)
    }

    pub(super) fn hit_test(&self, test: impl Fn(Point<Pixels>) -> Option<(usize, Option<usize>)> + 'static) {
        self.0.replace(Some(Rc::new(test)));
    }
    pub(super) fn test(&self) -> Option<ChartHitTest> {
        self.0.borrow().clone()
    }
}

/// The plot keeps its data. Only geometry and prepainted children cross
/// from prepaint to paint through GPUI's per-frame state.
pub trait Plot: 'static {
    /// Receive the current cursor and entrance fraction before layout.
    fn update(&mut self, _active: Option<usize>, _progress: f32) {}
    /// Description for the active descendant exposed to assistive technology.
    fn describe(&self, _index: usize) -> Option<String> {
        None
    }
    /// Per-frame state returned from prepaint.
    type Layout;
    /// An optional precise hit map, checked before the category hit test.
    fn cursor_marks(&self) -> Option<ChartHitTest> {
        None
    }
    /// Inherit chart typography for axis and mark labels.
    fn draws_labels(&self) -> bool {
        true
    }

    /// Reserve a separate root for click handling.
    fn actionable(&self) -> bool {
        false
    }

    /// Optional height when the parent sizes to content.
    fn intrinsic_height(&self) -> Option<Pixels> {
        None
    }

    /// Measure and position children, including any tooltip.
    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Self::Layout;

    /// Return just the geometry needed by the pointer listener after painting.
    fn paint(
        &mut self,
        layout: &mut Self::Layout,
        paths: super::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static;
}

/// Mount an independent [`crate::PlotRenderer`] using chart keyboard navigation,
/// pointer dispatch, reduced motion, accessible descriptions and scoped path caching.
#[derive(IntoElement)]
#[must_use]
pub struct PlotView<P: Plot> {
    id: Option<ElementId>,
    name: Option<SharedString>,
    len: usize,
    axis: Axis,
    keys: Vec<ElementId>,
    appear: bool,
    events: Events,
    plot: P,
    style: StyleRefinement,
}
struct Events {
    options: Features,
    interaction: Interaction,
    activate: Option<super::Activate>,
}

impl<P: Plot> PlotView<P> {
    selection_options!(events);
    activation!(events);

    /// Give the cursor the specified number of ordered destinations.
    pub fn new(id: impl Into<ElementId>, len: usize, plot: P) -> Self {
        Self {
            id: Some(id.into()),
            len,
            ..Self::new_static(plot)
        }
    }
    /// A stateless, noninteractive drawing.
    pub fn new_static(plot: P) -> Self {
        Self {
            id: None,
            name: None,
            len: 0,
            axis: Axis::Horizontal,
            keys: vec![],
            appear: false,
            events: Events {
                options: Features::default(),
                interaction: Interaction::new(true),
                activate: None,
            },
            plot,
            style: Default::default(),
        }
    }
    /// Use the vertical arrow keys to navigate.
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }
    /// Provide stable identities in display order.
    pub fn row_ids(mut self, ids: impl IntoIterator<Item = impl Into<ElementId>>) -> Self {
        self.keys = ids.into_iter().map(Into::into).collect();
        self.len = self.keys.len();
        self
    }
    /// Set the accessible name.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Animate the first appearance of a mounted plot.
    pub fn appear(mut self, enabled: bool) -> Self {
        self.appear = enabled;
        self
    }
}
impl<P: Plot> Styled for PlotView<P> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl<P: Plot> RenderOnce for PlotView<P> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(id) = self.id else {
            self.plot.update(None, 1.);
            return render_static(self.name, &self.style, self.plot, None, cx);
        };
        let mut root = self.events.options.root(
            (id, self.name),
            self.axis,
            Rows {
                interaction: self.events.interaction,
                len: self.len,
                keys: &self.keys,
                labels: &[],
                indices: &[],
            },
            window,
            cx,
        );
        let activation = Activation::bind(Some(&mut root), self.events.activate, self.keys, Vec::new());
        let progress = entrance(&root, self.appear, None, window, cx);
        self.plot.update(root.active, progress);
        let datum = root
            .active
            .filter(|_| window.is_a11y_active())
            .and_then(|i| self.plot.describe(i));
        if let Some(map) = activation {
            let plot = Actionable {
                plot: self.plot,
                map,
                len: self.len,
            };
            render(root, &self.style, plot, self.len > 0, None, datum, cx)
        } else {
            render(root, &self.style, self.plot, self.len > 0, None, datum, cx)
        }
    }
}

// Share one post-layout hit test for hover and activation. Only actionable
// standalone plots pay for the shared closure and the separate click root.
struct Actionable<P> {
    plot: P,
    map: Activation,
    len: usize,
}
impl<P: Plot> Plot for Actionable<P> {
    type Layout = P::Layout;
    fn actionable(&self) -> bool {
        true
    }
    fn draws_labels(&self) -> bool {
        self.plot.draws_labels()
    }
    fn intrinsic_height(&self) -> Option<Pixels> {
        self.plot.intrinsic_height()
    }
    fn cursor_marks(&self) -> Option<ChartHitTest> {
        self.map.test()
    }
    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> P::Layout {
        self.plot.prepaint(bounds, window, cx)
    }
    fn paint(
        &mut self,
        layout: &mut P::Layout,
        paths: super::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static {
        let hit = self.plot.paint(layout, paths, bounds, window, cx);
        let marks = self.plot.cursor_marks();
        let len = self.len;
        self.map.hit_test(move |at| {
            if !bounds.contains(&at) {
                return None;
            }
            marks
                .as_ref()
                .and_then(|test| test(at))
                .or_else(|| hit(at).map(|i| (i, None)))
                .filter(|(i, _)| *i < len)
        });
        |_| None
    }
}

struct PlotElement<P, E = Stateful<Div>> {
    root: Option<E>,
    mount: Option<ChartMount>,
    plot: P,
    cursor: Option<Entity<ChartCursor>>,
}

fn styled_root<E: Styled>(root: E, style: &StyleRefinement, labels: bool, cx: &App) -> E {
    let theme = cx.theme();
    let mut root = root
        .relative()
        .flex()
        .flex_col()
        .gap(theme.space().s12)
        .w_full()
        .h(theme.metrics().chart_height);
    // A tooltip supplies its own typography. Only labels and legends need
    // the chart's text style on GPUI's inherited style stack.
    if labels {
        root = super::parts::with_text_style(root, theme.typography().small).text_color(theme.muted_foreground);
    }
    root.style().refine(style);
    root
}

// A single plot needs no child layout when it fills the root exactly.
fn plot_fills_root(style: &StyleRefinement) -> bool {
    !style.padding.is_some()
        && !style.border_widths.is_some()
        && style.display.is_none()
        && style.flex_direction.is_none()
        && style.scrollbar_width.is_none()
        && !style.overflow.is_some()
        && style.opacity.is_none()
        && style.visibility.is_none()
        && !style.text.is_some()
}

fn lay_out_legend<E: Styled>(root: E, legend: Option<super::parts::Legend>) -> (E, Option<Div>) {
    use super::ChartLegendPosition;
    let Some(legend) = legend else {
        return (root, None);
    };
    let root = match legend.position {
        ChartLegendPosition::Bottom => root,
        ChartLegendPosition::Top => root.flex_col_reverse(),
        ChartLegendPosition::Right => root.flex_row(),
    };
    (root, Some(legend.body))
}

pub(super) fn render_static<P: Plot>(
    name: Option<SharedString>,
    style: &StyleRefinement,
    plot: P,
    legend: Option<super::parts::Legend>,
    cx: &App,
) -> AnyElement {
    let root = styled_root(div(), style, plot.draws_labels() || legend.is_some(), cx);

    let (mut root, legend) = lay_out_legend(root, legend);
    let mut element = PlotElement::<_, Div> {
        root: None,
        mount: None,
        plot,
        cursor: None,
    };
    if let Some(name) = name {
        // GPUI only publishes accessibility nodes with a scoped element ID.
        return root
            .id((ElementId::from(name.clone()), "static-chart"))
            .role(Role::Image)
            .aria_label(name)
            .child(element)
            .children(legend)
            .into_any();
    }
    if legend.is_none()
        && plot_fills_root(style)
        && (element.plot.intrinsic_height().is_none()
            || matches!(
                root.style().size.height,
                Some(Length::Definite(DefiniteLength::Absolute(_)))
            ))
    {
        element.root = Some(root);
        return element.into_any();
    }
    root.child(element).children(legend).into_any()
}

pub(super) fn render<P: Plot>(
    chart: ChartRoot,
    style: &StyleRefinement,
    plot: P,
    interactive: bool,
    legend: Option<super::parts::Legend>,
    datum: Option<String>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let root = styled_root(chart.root, style, plot.draws_labels() || legend.is_some(), cx);
    let (mut root, legend) = lay_out_legend(root, legend);
    // Keep the segmented bar's intrinsic height when the parent sizes to its contents.
    let fixed_height = matches!(
        root.style().size.height,
        Some(Length::Definite(DefiniteLength::Absolute(_)))
    );
    let standalone = !plot.actionable()
        && legend.is_none()
        && datum.is_none()
        && !chart.focus_visible
        && plot_fills_root(style)
        && (fixed_height || plot.intrinsic_height().is_none());
    let mut element = PlotElement {
        root: None,
        mount: Some(chart.mount),
        plot,
        cursor: interactive.then_some(chart.cursor),
    };
    if standalone {
        element.root = Some(root);
        return element.into_any();
    }
    let datum = datum.map(|text| {
        let id = Element::id(&root).expect("chart roots are keyed");
        chart_datum((id, "datum"), text).absolute().inset_0()
    });
    // A chart has no background, so a spread shadow would fill it. Draw the ring as a border
    // just outside the chart instead.
    let ring = chart.focus_visible.then(|| {
        let width = theme.metrics().focus_ring_width;
        let offset = -(theme.space().s2 + width);
        div()
            .absolute()
            .top(offset)
            .right(offset)
            .bottom(offset)
            .left(offset)
            .rounded(theme.radius().r8)
            .border(width)
            .border_color(theme.ring.opacity(0.5))
    });
    root.child(element)
        .children(legend)
        .children(datum)
        .children(ring)
        .into_any()
}

impl<P, E> PlotElement<P, E> {
    // Base stores the cursor and explicit focus handle. A lone plot has no
    // scroll offset or built-in click state for Div to retain. Keep its ID
    // for accessibility and inspection, and always scope paths by the root.
    fn interaction_id<'a>(
        id: Option<&'a GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &Window,
    ) -> Option<&'a GlobalElementId> {
        id.filter(|_| window.is_a11y_active() || inspector.is_some())
    }
}

impl<P: Plot, E: Element + InteractiveElement> Element for PlotElement<P, E> {
    type RequestLayoutState = ();
    type PrepaintState = (P::Layout, Option<Hitbox>);

    fn id(&self) -> Option<ElementId> {
        self.root.as_ref().and_then(Element::id)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.root.as_ref().and_then(Element::source_location)
    }

    fn a11y_role(&self) -> Option<Role> {
        self.root.as_ref().and_then(Element::a11y_role)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        if let Some(root) = &self.root {
            root.write_a11y_info(node);
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let layout = if let Some(root) = &mut self.root {
            let id = Self::interaction_id(id, inspector, window);
            root.interactivity()
                .request_layout(id, inspector, window, cx, |style, window, cx| {
                    window.request_layout(style, [], cx)
                })
        } else {
            let sizing = StyleRefinement::default().w_full().min_h_0();
            let sizing = match self.plot.intrinsic_height() {
                Some(height) => sizing.h(height).flex_auto(),
                None => sizing.flex_1(),
            };
            let mut style = Style::default();
            style.refine(&sizing);
            window.request_layout(style, [], cx)
        };
        (layout, ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let plot = &mut self.plot;
        if let Some(root) = &mut self.root {
            let id = Self::interaction_id(id, inspector, window);
            root.interactivity().prepaint(
                id,
                inspector,
                bounds,
                bounds.size,
                window,
                cx,
                |_, _, hitbox, window, cx| (plot.prepaint(bounds, window, cx), hitbox),
            )
        } else {
            let layout = plot.prepaint(bounds, window, cx);
            let hitbox = self
                .cursor
                .as_ref()
                .map(|_| window.insert_hitbox(bounds, HitboxBehavior::Normal));
            (layout, hitbox)
        }
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        (layout, hitbox): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let cursor = self.cursor.take();
        let paint = |window: &mut Window, cx: &mut App| {
            let paths = if self.mount.is_some() {
                super::parts::PathScope::Mounted(id)
            } else {
                super::parts::PathScope::Static
            };
            let index_at = self.plot.paint(layout, paths, bounds, window, cx);
            if let (Some(cursor), Some(hitbox)) = (cursor, hitbox.as_ref()) {
                track_pointer(cursor, hitbox.clone(), index_at, self.plot.cursor_marks(), window, cx);
            }
        };
        if let Some(root) = &mut self.root {
            let id = Self::interaction_id(id, inspector, window);
            root.interactivity()
                .paint(id, inspector, bounds, hitbox.as_ref(), window, cx, |_, window, cx| {
                    paint(window, cx)
                });
        } else {
            paint(window, cx);
        }
    }
}

/// Move the cursor to the category under the pointer and release it when the pointer leaves.
/// Call this while painting, after the chart's hitbox was inserted.
fn track_pointer(
    cursor: Entity<ChartCursor>,
    hitbox: Hitbox,
    index_at: impl Fn(Point<Pixels>) -> Option<usize> + 'static,
    marks: Option<ChartHitTest>,
    window: &mut Window,
    cx: &mut App,
) {
    let under = move |at: Point<Pixels>, window: &Window| {
        if !hitbox.is_hovered(window) {
            return (None, None);
        }
        if let Some((i, slot)) = marks.as_ref().and_then(|test| test(at)) {
            return (Some(i), slot);
        }
        (index_at(at), None)
    };
    // Scrolling moves the chart under a pointer that stays still, and no mouse event follows.
    // Compare against this frame's position so the cursor does not show a stale category.
    let now = under(window.mouse_position(), window);
    if cursor.read(cx).pointer_mark() != now {
        let moved = cursor.clone();
        cx.defer(move |cx| moved.update(cx, |cursor, cx| cursor.sync_mark(now.0, now.1, cx)));
    }
    let leave = cursor.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            let index = under(event.position, window);
            cursor.update(cx, |cursor, cx| cursor.hover_mark(index.0, index.1, cx));
        }
    });
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            leave.update(cx, |cursor, cx| cursor.hover(None, cx));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::plot_fills_root;
    use gpui::{FontWeight, StyleRefinement, Styled, Visibility};

    #[test]
    fn styles_that_change_the_content_box_keep_a_parent() {
        let style = StyleRefinement::default().size_full();
        assert!(plot_fills_root(&style));
        for styled in [
            style.clone().p_2(),
            style.clone().border_1(),
            style.clone().opacity(0.5),
            style.clone().overflow_hidden(),
            style.clone().font_weight(FontWeight::MEDIUM),
            style.clone().hidden(),
            StyleRefinement {
                visibility: Some(Visibility::Hidden),
                ..style
            },
        ] {
            assert!(!plot_fills_root(&styled));
        }
    }
}
