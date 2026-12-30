use super::toggle_phase;
use gpui::{
    AppContext, Context, HeadlessAppContext, IntoElement, NoopTextSystem, Render, TestAppContext, Window, div, px, size,
};
use std::sync::Arc;
use std::time::Duration;

struct Indicator {
    on: bool,
    progress: f32,
}

impl Render for Indicator {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.progress = toggle_phase("progress", self.on, Duration::from_millis(200), w, cx).0;
        div()
    }
}

#[test]
fn transitions_entrances_and_loading_share_one_window_callback() {
    use gpui::ParentElement as _;

    struct Surface;
    impl Render for Surface {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let start = cx.background_executor().now();
            super::begin_entrance(start, w, cx);
            let transition: treen_base::Transition = crate::Transition::new(Duration::from_millis(200));
            let _ = transition.visibility("panel", true, |time, _| time, w, cx);
            super::rise_in(div(), w, cx)
                .child(crate::skeleton_bar(px(60.), px(10.)))
                .child(crate::Progress::new("loading").loading(true))
        }
    }

    let mut app = crate::tests::themed_app();
    let (_, cx) = app.add_window_view(|_, _| Surface);
    for (reduced, callbacks) in [(false, 1), (true, 0)] {
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            cx.set_reduce_motion(reduced);
            w.refresh();
            w.draw(cx).clear(cx);
        });
        cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), callbacks));
    }
}

#[test]
fn loading_loops_only_request_frames_while_in_the_scroll_viewport() {
    use crate::{Progress, Sizable as _, skeleton_bar};
    use gpui::{
        AnyElement, InteractiveElement as _, ParentElement as _, ScrollHandle, StatefulInteractiveElement as _,
        Styled as _, point,
    };

    struct Viewport {
        scroll: ScrollHandle,
        loader: fn() -> AnyElement,
    }

    impl Render for Viewport {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let spacer = || div().h(px(100.)).flex_none();
            div()
                .id("viewport")
                .size(px(100.))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .child(spacer())
                .child(div().h(px(12.)).flex_none().child((self.loader)()))
                .child(spacer())
        }
    }

    let check = |name: &str, loader: fn() -> AnyElement| {
        let mut app = crate::tests::themed_app();
        let scroll = ScrollHandle::new();
        let (_, cx) = app.add_window_view(|_, _| Viewport {
            scroll: scroll.clone(),
            loader,
        });
        for reduced in [false, true] {
            cx.update(|w, cx| {
                cx.set_reduce_motion(reduced);
                w.simulate_next_frame(cx);
                // Touching either edge is fully clipped. One visible pixel must restart the loop.
                for (offset, visible) in [
                    (0., false),
                    (1., true),
                    (100., true),
                    (112., false),
                    (111., true),
                    (0., false),
                ] {
                    scroll.set_offset(point(px(0.), px(-offset)));
                    w.refresh();
                    w.draw(cx).clear(cx);
                    assert_eq!(
                        w.simulate_next_frame(cx),
                        usize::from(visible && !reduced),
                        "{name} at offset {offset}, reduced motion {reduced}"
                    );
                }
            });
        }
    };
    check("skeleton", || skeleton_bar(px(80.), px(12.)).into_any_element());
    check("styled skeleton", || {
        skeleton_bar(px(80.), px(12.)).rounded(px(3.)).into_any_element()
    });
    check("progress", || {
        Progress::new("bar").loading(true).with_size(px(12.)).into_any_element()
    });
}

#[test]
fn rapid_reversal_preserves_position_and_reduced_motion_snaps_to_target() {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(size(px(120.), px(80.)), |_, cx| {
            cx.new(|_| Indicator { on: true, progress: 0. })
        })
        .unwrap();
    let view = app.update(|cx| window.root(cx).unwrap());
    let sample = |app: &mut HeadlessAppContext, on: bool, reduced: bool| {
        app.update_window(window.into(), |_, w, cx| {
            cx.set_reduce_motion(reduced);
            view.update(cx, |indicator, _| indicator.on = on);
            w.refresh();
            w.draw(cx).clear(cx);
            view.read(cx).progress
        })
        .unwrap()
    };
    assert_eq!(sample(&mut app, true, false), 1.);
    assert_eq!(sample(&mut app, false, false), 1.);
    app.advance_clock(Duration::from_millis(50));
    let middle = sample(&mut app, false, false);
    assert!(middle > 0. && middle < 1.);
    assert_eq!(sample(&mut app, true, false), middle);
    app.advance_clock(Duration::from_millis(30));
    assert!(sample(&mut app, true, false) > middle);
    assert_eq!(sample(&mut app, false, true), 0.);
    assert_eq!(sample(&mut app, false, false), 0.);
    assert_eq!(sample(&mut app, true, false), 0.);
    app.advance_clock(Duration::from_millis(200));
    assert_eq!(sample(&mut app, true, false), 1.);
    assert_eq!(sample(&mut app, false, false), 1.);
    app.advance_clock(Duration::from_millis(200));
    assert_eq!(sample(&mut app, false, false), 0.);
}

#[test]
fn fade_slide_preserves_direction_and_limits_only_the_opacity() {
    use gpui::Styled as _;

    for (from, phase, top, opacity) in [
        (-8., 0., -8., 0.),
        (-8., 0.5, -4., 0.5),
        (0., 0.5, 0., 0.5),
        (8., 1., 0., 1.),
        (8., 1.25, -2., 1.),
        (8., -0.25, 10., 0.),
    ] {
        let mut panel = super::fade_slide(px(from))(div(), phase);
        assert_eq!(panel.style().inset.top, Some(px(top).into()));
        assert_eq!(panel.style().opacity, Some(opacity));
    }
}

#[test]
fn translucent_panels_never_show_their_own_drop_shadow_or_outline() {
    use gpui::{BoxShadow, Styled as _, black};

    let shadow = BoxShadow::new(px(0.), px(4.), black().opacity(0.12)).blur_radius(px(3.));
    let outline = BoxShadow::new(px(0.), px(0.), black().opacity(0.1)).spread_radius(px(1.));
    let inset = outline.clone().inset();
    let draw = |t| {
        let mut panel = div().shadow(vec![shadow.clone(), inset.clone(), outline.clone()]);
        panel = super::fade_slide(px(-8.))(panel, t);
        (panel.style().opacity.unwrap(), panel.style().box_shadow.take().unwrap())
    };
    for (t, opacity) in [(0., 0.), (0.25, 0.5), (0.5, 1.)] {
        let (alpha, layers) = draw(t);
        assert_eq!(alpha, opacity);
        assert_eq!(layers.as_slice(), std::slice::from_ref(&inset));
    }
    let (alpha, layers) = draw(0.75);
    assert_eq!(alpha, 1.);
    assert_eq!(layers[0].color, shadow.color.opacity(0.5));
    assert_eq!(layers[1], inset);
    assert_eq!(layers[2].color, outline.color.opacity(0.5));
    assert_eq!(draw(1.), (1., vec![shadow, inset, outline]));
}

#[test]
fn reduced_motion_uses_the_promised_endpoint_even_for_a_custom_easing() {
    use gpui::{Animation, AnimationExt as _, ParentElement as _};
    use std::{cell::Cell, rc::Rc};

    struct Pair {
        animation: Animation,
        native: Rc<Cell<Option<f32>>>,
        wrapped: Rc<Cell<Option<f32>>>,
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let native = self.native.clone();
            let wrapped = self.wrapped.clone();
            div()
                .child(div().with_animation("native", self.animation.clone(), move |d, t| {
                    native.set(Some(t));
                    d
                }))
                .child(super::animated(
                    div(),
                    "wrapped",
                    self.animation.clone(),
                    cx,
                    move |d, t| {
                        wrapped.set(Some(t));
                        d
                    },
                ))
        }
    }

    let once = Animation::new(Duration::from_secs(1)).with_easing(|t| 0.25 + 0.5 * t);
    for (animation, endpoint) in [(once.clone(), 0.75), (once.repeat(), 0.25)] {
        let mut app = TestAppContext::single();
        let (pair, cx) = app.add_window_view(|_, _| Pair {
            animation,
            native: Rc::default(),
            wrapped: Rc::default(),
        });
        let mut sample = |ms, reduced| {
            cx.executor().advance_clock(Duration::from_millis(ms));
            cx.update(|w, cx| {
                cx.set_reduce_motion(reduced);
                w.refresh();
                w.draw(cx).clear(cx);
                let pair = pair.read(cx);
                (pair.native.take().unwrap(), pair.wrapped.take().unwrap())
            })
        };
        assert_eq!(sample(0, false), (0.25, 0.25));
        assert_eq!(sample(500, false), (0.5, 0.5));
        assert_eq!(sample(0, true), (endpoint, 1.));
    }
}
