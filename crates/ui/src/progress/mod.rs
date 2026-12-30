//! Determinate bars and rings share a percentage and a motion curve. A loading bar has
//! no numeric value and shows a stationary segment when reduced motion is enabled.

use std::f32::consts::TAU;
use std::time::Instant;

use crate::{ActiveTheme as _, Sizable, Size, Transition, animation::loading};
use gpui::*;
use treen_base::feedback::{percent, progress};

const MAX_RING_STROKE: Pixels = px(5.);

/// A bar filling from its left.
#[derive(IntoElement)]
#[must_use]
pub struct Progress {
    id: ElementId,
    name: Option<SharedString>,
    value: f32,
    loading: bool,
    color: Option<Hsla>,
    size: Size,
    style: StyleRefinement,
}

// Assistive technology reports the actual value immediately, independently of animation.
fn indicator(
    id: ElementId,
    name: Option<SharedString>,
    value: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, f32) {
    let root = progress(id.clone(), name, value, window).relative();
    let Some(value) = value else { return (root, 0.) };
    let motion = cx.theme().motion_tokens();
    let shown = Transition::new(motion.duration_normal)
        .with_easing(motion.easing_move)
        .sample((id, "fill"), value, window, cx);
    (root, percent(shown))
}

impl Progress {
    /// Create a horizontal indicator at zero percent.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: None,
            value: 0.,
            loading: false,
            color: None,
            size: Size::XSmall,
            style: StyleRefinement::default(),
        }
    }

    /// Name the task independently of its changing progress.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// A share of the total, in the range 0 to 1.
    pub fn fraction(self, share: f32) -> Self {
        self.value(share * 100.)
    }

    /// A percentage, in the range 0 to 100.
    pub fn value(mut self, value: f32) -> Self {
        self.value = percent(value);
        self
    }

    /// Going on, how far not known.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Override the color of the filled portion.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Sizable for Progress {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Progress {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn loading_phase(id: &ElementId, window: &mut Window, cx: &App) -> f32 {
    struct LoadingStart(Instant);

    let now = cx.background_executor().now();
    let start = window.with_global_id(id.clone(), |id, window| {
        window.with_element_state(id, |start: Option<LoadingStart>, _| {
            let start = start.unwrap_or(LoadingStart(now));
            (start.0, start)
        })
    });
    loading::phase(now.duration_since(start), cx.theme().motion_tokens().loading.progress)
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().primary);
        let height = match self.size {
            Size::Size(h) => h,
            size => size.control(cx.theme()).progress_height,
        };
        let value = (!self.loading).then_some(self.value);
        let phase = (self.loading && !cx.reduce_motion()).then(|| loading_phase(&self.id, window, cx));
        let (root, shown) = indicator(self.id, self.name, value, window, cx);
        let mut root = root.w_full().h(height).rounded_full().overflow_hidden();
        root.style().refine(&self.style);
        // Like the ring, the segment is paint inside a single layout box.
        let track = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                if !loading::visible(bounds, window) {
                    return;
                }
                let (start, end) = if let Some(t) = phase {
                    // The segment can be clipped while the track is still visible.
                    loading::request_frame(window, cx);
                    let trailing = AnimationPhase(t).interpolate_between_clamped(0.5..=1., 0., 1.);
                    (ease_in_out(trailing), 1. - ease_in_out(1. - t))
                } else if self.loading {
                    (0.325, 0.675)
                } else {
                    (0., shown / 100.)
                };
                if end > start {
                    // Use the painted edges to cap the radius of very short segments.
                    let edge = |fraction| window.pixel_snap(bounds.left() + bounds.size.width * fraction);
                    let mut bar = bounds;
                    bar.origin.x = edge(start);
                    bar.size.width = edge(end) - bar.origin.x;
                    let radius = bar.size.width.min(bar.size.height) / 2.;
                    window.paint_quad(fill(bar, color).corner_radii(radius).border_color(color.opacity(0.)));
                }
            },
        )
        .absolute()
        .size_full()
        .rounded_full()
        .bg(cx.theme().muted);
        root.child(track)
    }
}

/// A ring filling clockwise from the top. Explicit pixel sizes set the outer diameter.
#[derive(IntoElement)]
#[must_use]
pub struct ProgressCircle {
    id: ElementId,
    name: Option<SharedString>,
    value: f32,
    color: Option<Hsla>,
    size: Size,
}

impl ProgressCircle {
    /// Create a circular indicator at zero percent.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: None,
            value: 0.,
            color: None,
            size: Size::Medium,
        }
    }

    /// Name the task independently of its changing progress.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// A share of the total, in the range 0 to 1.
    pub fn fraction(self, share: f32) -> Self {
        self.value(share * 100.)
    }

    /// A percentage, in the range 0 to 100.
    pub fn value(mut self, value: f32) -> Self {
        self.value = percent(value);
        self
    }

    /// Override the color of the filled arc.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Sizable for ProgressCircle {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl RenderOnce for ProgressCircle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().primary);
        let (root, shown) = indicator(self.id, self.name, Some(self.value), window, cx);
        let side = match self.size {
            Size::Size(s) => s,
            size => size.control(cx.theme()).progress_height * 2.,
        };
        let ring = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let Some(track) = ring_path(bounds, 100.) else { return };
                let fill = if shown == 100. {
                    Some(track.clone())
                } else {
                    ring_path(bounds, shown)
                };
                window.paint_path(track, color.opacity(0.2));
                if let Some(fill) = fill {
                    window.paint_path(fill, color);
                }
            },
        )
        .absolute()
        .size_full();
        root.flex_none().size(side).child(ring)
    }
}

fn ring_path(bounds: Bounds<Pixels>, percent: f32) -> Option<Path> {
    let side = bounds.size.width.min(bounds.size.height);
    if percent <= 0. || side <= px(0.) {
        return None;
    }
    let stroke = (side * 0.15).min(MAX_RING_STROKE);
    let radius = (side - stroke) / 2.;
    let radii = point(radius, radius);
    let center = bounds.center();
    let top = point(center.x, center.y - radius);
    let mut path = PathBuilder::stroke(stroke);
    path.move_to(top);
    if percent >= 100. {
        // SVG arcs with identical endpoints are empty. Join two half circles instead.
        path.arc_to(radii, px(0.), false, true, point(center.x, center.y + radius));
        path.arc_to(radii, px(0.), false, true, top);
        path.close();
    } else {
        let (sin, cos) = (percent / 100. * TAU).sin_cos();
        let end = point(center.x + radius * sin, center.y - radius * cos);
        path.arc_to(radii, px(0.), percent > 50., true, end);
    }
    path.build().ok()
}

/// The compact bar used in rows, dialogs and page summaries.
pub fn progress_bar_fraction(id: impl Into<ElementId>, share: f32) -> Progress {
    Progress::new(id).small().fraction(share)
}

#[cfg(test)]
mod tests {
    use super::{Progress, ProgressCircle, progress_bar_fraction, ring_path};
    use crate::{ActiveTheme as _, Sizable, tests::themed_app};
    use gpui::{
        Bounds, ContentMask, Context, IntoElement, PaintedPath, ParentElement, Render, Styled, Window, black, div,
        point, px, size,
    };

    #[test]
    fn fractions_and_percentages_agree() {
        for (share, percent) in [
            (-0.1, 0.),
            (0., 0.),
            (0.65, 65.),
            (1., 100.),
            (1.1, 100.),
            (f32::NAN, 0.),
            (f32::NEG_INFINITY, 0.),
            (f32::INFINITY, 100.),
        ] {
            assert_eq!(progress_bar_fraction("bar", share).value, percent);
            assert_eq!(ProgressCircle::new("circle").fraction(share).value, percent);
        }
        assert_eq!(Progress::new("bar").value(65.).value, 65.);
    }

    #[test]
    fn quarter_ring_paints_the_upper_right_and_full_ring_closes() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(100.)));
        assert!(ring_path(bounds, 0.).is_none());
        assert!(ring_path(Bounds::default(), 100.).is_none());
        let painted = |percent, x, y| {
            let path = ring_path(bounds, percent).unwrap();
            let clip = Bounds::new(point(px(x), px(y)), size(px(12.), px(12.)));
            PaintedPath::new(path, 1., ContentMask { bounds: clip }, black().into()).tile_count() != 0
        };
        assert!(painted(25., 88., 30.));
        assert!(!painted(25., 20., 98.));
        assert!(painted(100., 88., 30.));
        assert!(painted(100., 20., 98.));
    }

    struct Meters {
        value: f32,
        loading: bool,
    }

    impl Render for Meters {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let bar = Progress::new("bar")
                .accessibility_label("Upload")
                .value(self.value)
                .loading(self.loading);
            div()
                .w(px(200.))
                .child(if self.loading {
                    bar.bg(cx.theme().destructive)
                } else {
                    bar
                })
                .child(
                    ProgressCircle::new("ring")
                        .accessibility_label("Download")
                        .large()
                        .value(self.value),
                )
        }
    }

    #[test]
    fn loading_bar_trailing_edge_starts_after_half_a_cycle() {
        for period_ms in [1000, 400] {
            check_loading_cycle(period_ms);
        }
    }

    fn check_loading_cycle(period_ms: u64) {
        use std::time::Duration;

        let mut app = themed_app();
        app.update(|cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.loading.progress = Duration::from_millis(period_ms);
            config.resolve().unwrap().install(cx);
        });
        let (_, cx) = app.add_window_view(|_, _| Meters {
            value: 0.,
            loading: true,
        });
        let clock = cx.executor();
        cx.update(|w, cx| {
            cx.set_reduce_motion(false);
            w.draw(cx).clear(cx);
        });
        for (left, width) in [(0., 25.), (0., 100.), (100., 75.)] {
            clock.advance_clock(Duration::from_millis(period_ms / 4));
            cx.update(|w, cx| {
                w.simulate_next_frame(cx);
                w.refresh();
                w.draw(cx).clear(cx);
                let bar = w
                    .painted_quads()
                    .into_iter()
                    .find(|q| q.background.as_solid() == Some(cx.theme().primary))
                    .expect("loading segment")
                    .bounds
                    .map(|v| px(v.as_f32() / w.scale_factor()));
                assert_eq!((bar.left(), bar.size.width), (px(left), px(width)));
            });
        }
    }

    #[test]
    fn a_short_segment_keeps_its_round_ends_inside_the_painted_width() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Meters {
            value: 1.1,
            loading: false,
        });
        for scale in [1., 1.5, 2.] {
            cx.simulate_scale_factor_change(scale);
            cx.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.refresh();
                w.draw(cx).clear(cx);
                let bar = w
                    .painted_quads()
                    .into_iter()
                    // GPUI may split off a square interior from the rounded edges.
                    .find(|q| {
                        q.background.as_solid() == Some(cx.theme().primary) && q.corner_radii.top_left.as_f32() > 0.
                    })
                    .unwrap();
                assert_eq!(bar.corner_radii.top_left.as_f32() * 2., bar.bounds.size.width.as_f32());
            });
        }
    }

    #[test]
    fn reduced_motion_draws_the_target_and_only_known_progress_has_a_value() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Meters {
            value: 0.,
            loading: false,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            for (value, loading, width) in [
                (0., false, 0.),
                (25., false, 50.),
                (65., false, 130.),
                (100., false, 200.),
                (75., true, 70.),
            ] {
                view.update(cx, |meters, cx| {
                    *meters = Meters { value, loading };
                    cx.notify();
                });
                w.refresh();
                w.draw(cx).clear(cx);
                let quads = w.painted_quads();
                let bar_width = |color| {
                    quads
                        .iter()
                        .rev()
                        .find(|q| q.background.as_solid() == Some(color))
                        .map_or(0., |q| q.bounds.size.width.as_f32() / w.scale_factor())
                };
                assert_eq!(bar_width(cx.theme().muted), 200.);
                if loading {
                    assert_eq!(bar_width(cx.theme().destructive), 200.);
                }
                assert_eq!(bar_width(cx.theme().primary), width);
                let nodes = crate::tests::accessibility_nodes(w);
                for task in ["Upload", "Download"] {
                    assert!(
                        nodes
                            .values()
                            .any(|node| node["aria"]["role"] == "ProgressIndicator" && node["aria"]["label"] == task)
                    );
                }
                let indicators = nodes
                    .values()
                    .map(|n| &n["aria"])
                    .filter(|a| a["role"] == "ProgressIndicator");
                let mut known = 0;
                let mut unknown = 0;
                for node in indicators {
                    assert_eq!(node["min_numeric_value"], 0.);
                    assert_eq!(node["max_numeric_value"], 100.);
                    if let Some(percent) = node.get("numeric_value") {
                        assert_eq!(percent, value);
                        known += 1;
                    } else {
                        unknown += 1;
                    }
                }
                assert_eq!((known, unknown), if loading { (1, 1) } else { (2, 0) });
            }
        });
    }

    #[test]
    fn bars_and_rings_follow_the_theme_unless_a_size_is_explicit() {
        use gpui::InteractiveElement as _;
        struct Sizes;
        impl Render for Sizes {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let marker = |name: &'static str| div().debug_selector(|| name.into()).h(px(1.));
                div()
                    .flex()
                    .flex_col()
                    .child(Progress::new("bar").small())
                    .child(marker("end-bar"))
                    .child(ProgressCircle::new("ring").small())
                    .child(marker("end-ring"))
                    .child(Progress::new("explicit").with_size(px(5.)))
                    .child(marker("end-explicit"))
                    .child(ProgressCircle::new("explicit-ring").with_size(px(32.)))
                    .on_children_prepainted(|bounds, _, _| assert_eq!(bounds[6].size, gpui::size(px(32.), px(32.))))
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sizes);
        for height in [6., 9.] {
            cx.update(|w, cx| {
                let mut config = treen_theme::ThemeConfig::default();
                config.tokens.control.sm.progress_height = px(height);
                config.resolve().unwrap().install(cx);
                w.refresh();
                w.draw(cx).clear(cx);
            });
            let bar = cx.debug_bounds("end-bar").unwrap();
            let ring = cx.debug_bounds("end-ring").unwrap();
            let explicit = cx.debug_bounds("end-explicit").unwrap();
            assert_eq!(bar.top(), px(height));
            assert_eq!(ring.top() - bar.bottom(), px(height * 2.));
            assert_eq!(explicit.top() - ring.bottom(), px(5.));
        }
    }
}
