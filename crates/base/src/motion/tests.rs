use super::Transition;
use gpui::{AnimationPhase, Context, IntoElement, Pixels, Render, TestAppContext, Window, div, linear, px, quadratic};
use std::time::Duration;

struct Probe {
    target: Pixels,
    duration: Duration,
    ease: fn(f32) -> f32,
    position: Pixels,
    phase: AnimationPhase,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            target: px(20.),
            duration: Duration::from_millis(300),
            ease: linear,
            position: px(0.),
            phase: AnimationPhase(0.),
        }
    }
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let movement = Transition::new(self.duration).with_easing(self.ease);
        self.position = movement.sample("offset", self.target, window, cx);
        self.phase = movement.phase("details", self.target > px(20.), window, cx);
        div()
    }
}

#[test]
fn reversing_uses_the_previous_duration_and_curve_until_the_handoff() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Probe::default());
    let clock = cx.executor();
    let mut frame = |change: fn(&mut Probe)| {
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            view.update(cx, |view, _| change(view));
            w.refresh();
            w.draw(cx).clear(cx);
            let probe = view.read(cx);
            (probe.position, probe.phase.0, w.simulate_next_frame(cx))
        })
    };
    assert_eq!(frame(|_| {}), (px(20.), 0., 0));
    assert_eq!(frame(|p| p.target = px(100.)), (px(20.), 0., 1));
    clock.advance_clock(Duration::from_millis(150));
    let reversed = frame(|p| {
        p.target = px(20.);
        p.duration = Duration::from_millis(500);
        p.ease = quadratic;
    });
    assert_eq!(reversed, (px(60.), 0.5, 1));
    clock.advance_clock(Duration::from_millis(250));
    assert_eq!(frame(|_| {}), (px(50.), 0.375, 1));
    clock.advance_clock(Duration::from_millis(250));
    assert_eq!(frame(|_| {}), (px(20.), 0., 0));
}

#[test]
fn crossing_the_target_does_not_end_an_overshooting_transition() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Probe {
        ease: |t| t * 2.,
        ..Probe::default()
    });
    let clock = cx.executor();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.update(cx, |probe, cx| {
            probe.target = px(100.);
            cx.notify();
        });
        w.refresh();
        w.draw(cx).clear(cx);
    });
    for (dt, expected, callbacks) in [(150, 100., 1), (75, 140., 1), (75, 100., 0)] {
        clock.advance_clock(Duration::from_millis(dt));
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).position, px(expected));
            assert_eq!(w.simulate_next_frame(cx), callbacks);
        });
    }
}

#[test]
fn unordered_targets_stop_scheduling_and_the_next_valid_sample_starts_fresh() {
    #[derive(Default)]
    struct Number {
        target: f32,
        shown: f32,
    }
    impl Render for Number {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.shown = Transition::new(Duration::from_millis(100)).sample("value", self.target, w, cx);
            div()
        }
    }

    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Number::default());
    let clock = cx.executor();
    for (target, expected, callbacks) in [
        (0., 0., 0),
        (10., 0., 1),
        (f32::NAN, f32::NAN, 0),
        (f32::NAN, f32::NAN, 0),
        (5., 5., 0),
        (15., 5., 1),
    ] {
        clock.advance_clock(Duration::from_millis(50));
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            view.update(cx, |p, _| p.target = target);
            w.refresh();
            w.draw(cx).clear(cx);
            let value = view.read(cx).shown;
            assert!(value == expected || (value.is_nan() && expected.is_nan()));
            assert_eq!(w.simulate_next_frame(cx), callbacks);
        });
    }
}

#[test]
fn visibility_can_end_an_interrupted_entrance_without_an_extra_frame() {
    #[derive(Default)]
    struct Panel {
        visible: bool,
        phase: f32,
    }

    impl Render for Panel {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.phase = Transition::new(Duration::from_millis(200))
                .visibility(
                    "panel",
                    self.visible,
                    |duration, shown| {
                        assert_eq!(duration, Duration::from_millis(200));
                        assert_eq!(shown, 0.5);
                        Duration::ZERO
                    },
                    window,
                    cx,
                )
                .0;
            div()
        }
    }

    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Panel::default());
    let clock = cx.executor();
    for (elapsed, visible, expected, frames) in [(0, true, 0., 1), (100, false, 0., 0), (50, false, 0., 0)] {
        clock.advance_clock(Duration::from_millis(elapsed));
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            view.update(cx, |panel, _| panel.visible = visible);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).phase, expected);
            assert_eq!(
                w.simulate_next_frame(cx),
                frames,
                "visible={visible}, elapsed={elapsed}"
            );
        });
    }
}

#[test]
fn skipping_motion_discards_the_previous_run() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Probe::default());
    for (target, ms, reduced, expected) in [
        (20., 200, false, 20.),
        (100., 200, false, 20.),
        (100., 0, false, 100.),
        (20., 200, false, 100.),
        (20., 200, true, 20.),
        (20., 200, false, 20.),
    ] {
        cx.update(|w, cx| {
            cx.set_reduce_motion(reduced);
            view.update(cx, |p, _| {
                p.target = px(target);
                p.duration = Duration::from_millis(ms);
            });
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).position, px(expected));
        });
    }
}
