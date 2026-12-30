//! Loading placeholders that preserve the height of the text or controls they replace.

use std::collections::HashSet;
use std::time::Instant;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::{ActiveTheme as _, Size, animation::loading};

/// A pulsing placeholder that respects the caller's size, corners and opacity.
#[derive(IntoElement)]
#[must_use]
pub struct Skeleton {
    width: DefiniteLength,
    kind: Shape,
    style: Option<Box<StyleRefinement>>,
}

enum Shape {
    Bar(Pixels),
    Control(Size),
    Block,
    Figure(Pixels),
}

/// All windows share a clock, but only the window that drew a placeholder reports it.
#[derive(Default)]
struct SkeletonState {
    rendered: HashSet<WindowId>,
    start: Option<Instant>,
    opacity: Option<f32>,
}

impl Global for SkeletonState {}

impl SkeletonState {
    fn take(id: WindowId, cx: &mut App) -> bool {
        cx.has_global::<Self>() && cx.global_mut::<Self>().rendered.remove(&id)
    }

    fn draw(window: &Window, cx: &mut App) -> f32 {
        let id = window.window_handle().window_id();
        if !cx.has_global::<Self>() {
            cx.on_window_closed(|cx, id| {
                Self::take(id, cx);
            })
            .detach();
            cx.set_global(Self::default());
        }
        if !cx.global::<Self>().rendered.contains(&id) {
            cx.global_mut::<Self>().rendered.insert(id);
        }
        if cx.reduce_motion() {
            return 0.5;
        }
        if let Some(opacity) = cx.global::<Self>().opacity {
            return opacity;
        }
        // Sample once per draw pass so all bars have the same shade.
        let now = cx.background_executor().now();
        let period = cx.theme().motion_tokens().loading.skeleton;
        let state = cx.global_mut::<Self>();
        let elapsed = now.duration_since(*state.start.get_or_insert(now));
        let phase = loading::phase(elapsed, period);
        let opacity = 1. - bounce(ease_in_out)(phase) * 0.5;
        state.opacity = Some(opacity);
        cx.defer(|cx| cx.global_mut::<Self>().opacity = None);
        opacity
    }
}

impl Skeleton {
    fn new(width: impl Into<DefiniteLength>, kind: Shape) -> Self {
        Self {
            width: width.into(),
            kind,
            style: None,
        }
    }

    /// Whether this window drew any placeholders since the previous call or since it opened.
    pub fn take_rendered(window: &Window, cx: &mut App) -> bool {
        SkeletonState::take(window.window_handle().window_id(), cx)
    }
}

impl Styled for Skeleton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let opacity = SkeletonState::draw(window, cx);
        let theme = cx.theme();
        let gray = theme.muted;
        let (height, radius, color): (Length, _, _) = match self.kind {
            Shape::Bar(h) => (h.into(), (h / 2.).min(theme.radius().r8), gray),
            Shape::Control(size) => (size.control_height(theme).into(), size.control_radius(theme), gray),
            Shape::Block => (relative(1.).into(), theme.radius().r10, gray.opacity(0.5)),
            Shape::Figure(h) => (h.into(), theme.radius().r8, gray),
        };
        if let Some(style) = self.style {
            let bar = div()
                .w(self.width)
                .h(height)
                .rounded(radius)
                .bg(color)
                .map(crate::overrides(&style))
                .opacity(style.opacity.unwrap_or(1.) * opacity);
            return loading::Surface(bar).into_any_element();
        }
        let corners = Corners::from(radius);
        crate::style::graphic::rectangle(size(self.width.into(), height), move |bounds, window, cx| {
            if !loading::visible(bounds, window) {
                return;
            }
            loading::request_frame(window, cx);
            window.paint_quad(
                fill(bounds, color.opacity(opacity)).corner_radii(corners.clamp_radii_for_quad_size(bounds.size)),
            );
        })
        .into_any_element()
    }
}

/// Reserve a bar with an explicit width, for example `px(80.)` or `relative(0.5)`.
pub fn skeleton_bar(width: impl Into<DefiniteLength>, height: Pixels) -> Skeleton {
    Skeleton::new(width, Shape::Bar(height))
}

/// Keep the space and corners of a button or field while its data loads.
pub fn skeleton_control(width: impl Into<DefiniteLength>, size: Size) -> Skeleton {
    Skeleton::new(width, Shape::Control(size))
}

/// Fill the parent with a low-contrast placeholder.
pub fn skeleton_block() -> Skeleton {
    Skeleton::new(relative(1.), Shape::Block)
}

fn line_of(font_size: Pixels, bar: Skeleton) -> Div {
    // Resolve fractional bars against the full row, including in a centered column.
    let width = match bar.width {
        DefiniteLength::Fraction(_) => relative(1.),
        width => width,
    };
    div()
        .relative()
        .w(width)
        .text_size(font_size)
        // A nonbreaking space reserves the inherited line height.
        .child("\u{a0}")
        .child(div().absolute().inset_0().flex().items_center().child(bar))
}

/// Reserve a line of text with a bar three quarters of the font size.
pub fn text_line(font_size: Pixels, width: impl Into<DefiniteLength>) -> Div {
    line_of(font_size, skeleton_bar(width, (font_size * 0.75).round()))
}

/// Reserve a line for a large number, with a bar matching the height of its digits.
pub fn figure_line(font_size: Pixels, width: impl Into<DefiniteLength>) -> Div {
    line_of(
        font_size,
        Skeleton::new(width, Shape::Figure((font_size * 0.65).round())),
    )
}

/// Show the content when available, reserving one line of text while loading.
pub fn or_bar(words: Option<impl IntoElement>, font_size: Pixels, width: impl Into<DefiniteLength>) -> AnyElement {
    match words {
        Some(words) => words.into_any_element(),
        None => text_line(font_size, width).into_any_element(),
    }
}

/// Show the supplied number or a matching placeholder while it loads.
pub fn or_figure(figure: Option<impl IntoElement>, font_size: Pixels, width: impl Into<DefiniteLength>) -> AnyElement {
    match figure {
        Some(figure) => figure.into_any_element(),
        None => figure_line(font_size, width).into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Skeleton, SkeletonState, or_bar, skeleton_bar};
    use crate::{ActiveTheme as _, tests::themed_app};
    use gpui::{AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, px, relative, size};

    struct Status(Option<&'static str>);

    impl Render for Status {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            or_bar(self.0, px(14.), px(100.))
        }
    }

    #[test]
    fn closing_one_window_discards_only_its_own_pending_frame() {
        let mut app = themed_app();
        let mut other_app = app.clone();
        let (_, first) = app.add_window_view(|_, _| Status(None));
        let (_, other) = other_app.add_window_view(|_, _| Status(None));
        for window in [&mut *first, &mut *other] {
            window.update(|w, cx| w.draw(cx).clear(cx));
        }
        first.update(|window, _| window.remove_window());
        other.update(|window, cx| {
            assert_eq!(cx.global::<SkeletonState>().rendered.len(), 1);
            assert!(Skeleton::take_rendered(window, cx));
            assert!(!Skeleton::take_rendered(window, cx));
        });
    }

    #[test]
    fn frame_requests_follow_platform_frames_across_app_updates() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Status(None));
        cx.update(|w, cx| {
            cx.set_reduce_motion(false);
            w.simulate_next_frame(cx);
        });
        for _ in 0..2 {
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            });
        }
        cx.update(|w, cx| {
            assert_eq!(w.simulate_next_frame(cx), 1);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(w.simulate_next_frame(cx), 1);
        });
    }

    #[test]
    fn replacing_the_last_placeholder_stops_the_animation() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Status(None));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(Skeleton::take_rendered(w, cx));
            view.update(cx, |this, cx| {
                this.0 = Some("Ready");
                cx.notify();
            });
            w.simulate_next_frame(cx);
            w.draw(cx).clear(cx);
            assert!(!Skeleton::take_rendered(w, cx));
            assert_eq!(w.simulate_next_frame(cx), 0);
        });
    }

    #[test]
    fn plain_and_styled_bars_share_one_pulse_and_stop_with_reduced_motion() {
        use gpui::{HeadlessAppContext, NoopTextSystem};
        use std::{sync::Arc, time::Duration};

        struct Bars;
        impl Render for Bars {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(200.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(skeleton_bar(relative(0.5), px(16.)))
                    .child(skeleton_bar(px(60.), px(16.)).w(px(100.)).rounded(px(3.)).opacity(0.5))
                    .children((0..10).map(|_| skeleton_bar(px(100.), px(16.))))
            }
        }
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(treen_theme::init);
        let handle = app
            .open_window(size(px(240.), px(240.)), |_, cx| cx.new(|_| Bars))
            .unwrap();
        let sample = |app: &mut HeadlessAppContext, reduced, alpha, callbacks| {
            app.update_window(handle.into(), |_, w, cx| {
                w.simulate_next_frame(cx);
                cx.set_reduce_motion(reduced);
                w.refresh();
                w.draw(cx).clear(cx);
                // GPUI can split a rounded fill into an interior and masked strips.
                let mut rows = [false; 12];
                for q in w.painted_quads() {
                    let y = q.bounds.origin.y.as_f32() / w.scale_factor();
                    let row = (y / 16.) as usize;
                    assert_eq!(y, row as f32 * 16.);
                    assert_eq!(q.bounds.size.width.as_f32() / w.scale_factor(), 100.);
                    assert_eq!(q.bounds.size.height.as_f32() / w.scale_factor(), 16.);
                    let opacity = if row == 1 { alpha * 0.5 } else { alpha };
                    assert_eq!(q.background.as_solid(), Some(cx.theme().muted.opacity(opacity)));
                    let radius = q.corner_radii.top_left.as_f32() / w.scale_factor();
                    if radius > 0. {
                        assert_eq!(radius, if row == 1 { 3. } else { cx.theme().radius().r8.into() });
                        rows[row] = true;
                    }
                }
                assert!(rows.into_iter().all(|painted| painted));
                assert_eq!(w.simulate_next_frame(cx), callbacks);
            })
            .unwrap();
        };
        sample(&mut app, false, 1., 1);
        app.advance_clock(Duration::from_secs(1));
        sample(&mut app, false, 0.5, 1);
        app.advance_clock(Duration::from_secs(1));
        sample(&mut app, false, 1., 1);
        app.update(|cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.loading.skeleton = Duration::from_millis(400);
            config.resolve().unwrap().install(cx);
        });
        app.advance_clock(Duration::from_millis(200));
        sample(&mut app, false, 0.5, 1);
        app.advance_clock(Duration::from_millis(200));
        sample(&mut app, false, 1., 1);
        sample(&mut app, true, 0.5, 0);
    }

    #[test]
    fn a_one_pixel_bar_and_a_full_width_bar_have_distinct_layouts() {
        use super::{figure_line, text_line};
        use gpui::AvailableSpace;

        let mut app = themed_app();
        let cx = app.add_empty_window();
        cx.draw(Default::default(), size(px(200.), px(120.)), |w, cx| {
            cx.set_reduce_motion(true);
            let space = size(px(200.).into(), AvailableSpace::MinContent);
            for (mut element, expected) in [
                (skeleton_bar(px(1.), px(10.)).into_any_element(), px(1.)),
                (skeleton_bar(relative(1.), px(10.)).into_any_element(), px(200.)),
                (skeleton_bar(relative(0.5), px(10.)).into_any_element(), px(100.)),
                (text_line(px(14.), px(1.)).into_any_element(), px(1.)),
                (figure_line(px(14.), relative(0.5)).into_any_element(), px(200.)),
            ] {
                assert_eq!(element.layout_as_root(space, w, cx).width, expected);
            }
            div()
        });
    }

    #[test]
    fn controls_prepared_before_installation_use_the_rendering_theme() {
        use super::skeleton_control;
        use crate::Size;
        use gpui::AvailableSpace;

        let children = [
            skeleton_control(relative(1.), Size::Medium),
            skeleton_control(relative(1.), Size::Medium).opacity(0.8),
            skeleton_control(relative(1.), Size::Medium).h(px(12.)),
        ];
        let mut app = themed_app();
        let cx = app.add_empty_window();
        cx.update(|_, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.control.md.height = px(40.);
            config.resolve().unwrap().install(cx);
            cx.set_reduce_motion(true);
        });
        cx.draw(Default::default(), size(px(100.), px(100.)), |w, cx| {
            for (child, expected) in children.into_iter().zip([40., 40., 12.]) {
                let space = size(px(100.).into(), AvailableSpace::MinContent);
                let bounds = child.into_any_element().layout_as_root(space, w, cx);
                assert_eq!(bounds.height, px(expected));
            }
            div()
        });
    }
}
