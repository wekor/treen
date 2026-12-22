//! Staggered entrances share one clock per group and one frame request per window.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::*;
use treen_base::motion::request_frame;
use treen_theme::{ActiveTheme as _, EntranceMotion};

struct Entrance {
    view: EntityId,
    elapsed: Duration,
    timing: EntranceMotion,
    index: Cell<u32>,
    fading: Cell<bool>,
}

#[derive(Default)]
struct Entrances(HashMap<WindowId, Entrance>);

impl Global for Entrances {}

/// Register only this frame's surfaces. The window callback keeps its own result even if
/// another window draws before the next frame.
pub fn begin_entrance<V: 'static>(start: Instant, window: &Window, cx: &mut Context<V>) {
    if cx.reduce_motion() {
        return;
    }
    let view = cx.entity_id();
    let handle = window.window_handle();
    let id = handle.window_id();
    let elapsed = cx.background_executor().now().saturating_duration_since(start);
    let timing = cx.theme().motion_tokens().entrance;
    let previous = cx.default_global::<Entrances>().0.insert(
        id,
        Entrance {
            view,
            elapsed,
            timing,
            index: Cell::new(0),
            fading: Cell::new(false),
        },
    );
    // A second group in this window replaces the current draw-order counter.
    // Preserve the first group's notification and reuse its deferred cleanup.
    if let Some(previous) = previous {
        if previous.fading.get() {
            request_frame(previous.view, window, cx);
        }
        return;
    }
    cx.defer(move |cx| {
        if let Some(group) = cx.global_mut::<Entrances>().0.remove(&id)
            && group.fading.get()
        {
            let _ = handle.update(cx, |_, window, cx| request_frame(group.view, window, cx));
        }
    });
}

/// Fade and translate in draw order without changing the space reserved by layout.
/// With overlapping window draws use [`rise_in`] to specify the owning window.
pub fn rise<E: Styled>(element: E, cx: &App) -> E {
    let group = cx
        .try_global::<Entrances>()
        .filter(|groups| groups.0.len() == 1)
        .and_then(|groups| groups.0.values().next());
    apply_entrance(element, group)
}

/// Join the entrance registered for this window, even during nested window updates.
pub fn rise_in<E: Styled>(element: E, window: &Window, cx: &App) -> E {
    let group = cx
        .try_global::<Entrances>()
        .and_then(|groups| groups.0.get(&window.window_handle().window_id()));
    apply_entrance(element, group)
}

fn apply_entrance<E: Styled>(element: E, group: Option<&Entrance>) -> E {
    let Some(group) = group else { return element };
    let i = group.index.get();
    group.index.set(i + 1);
    let timing = group.timing;
    let elapsed = group.elapsed.saturating_sub(timing.stagger.saturating_mul(i));
    if elapsed >= timing.duration {
        return element;
    }
    group.fading.set(true);
    let remaining = quadratic(1. - elapsed.div_duration_f32(timing.duration));
    element
        .opacity(1. - remaining)
        .relative()
        .top(timing.distance * remaining)
}

#[cfg(test)]
mod tests {
    use super::{Entrances, begin_entrance, rise, rise_in};
    use gpui::{AppContext as _, TestAppContext, div, px};
    use std::time::{Duration, Instant};

    #[test]
    fn the_theme_controls_stagger_displacement_and_duration() {
        use gpui::Styled as _;

        let mut app = crate::tests::themed_app();
        let view = app.update(|cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.entrance = treen_theme::EntranceMotion {
                stagger: Duration::from_millis(100),
                duration: Duration::from_millis(200),
                distance: px(24.),
            };
            config.resolve().unwrap().install(cx);
            cx.new(|_| ())
        });
        let cx = app.add_empty_window();
        cx.update(|w, cx| {
            view.update(cx, |_, cx| {
                let start = cx.background_executor().now() - Duration::from_millis(200);
                begin_entrance(start, w, cx);
                let mut first = rise_in(div(), w, cx);
                let mut second = rise_in(div(), w, cx);
                let mut third = rise_in(div(), w, cx);
                assert_eq!(first.style().opacity, None);
                assert_eq!(second.style().opacity, Some(0.75));
                assert_eq!(second.style().inset.top, Some(px(6.).into()));
                assert_eq!(third.style().opacity, Some(0.));
                assert_eq!(third.style().inset.top, Some(px(24.).into()));
            });
        });
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            cx.set_reduce_motion(true);
            view.update(cx, |_, cx| {
                begin_entrance(cx.background_executor().now(), w, cx);
                assert_eq!(rise_in(div(), w, cx).style().opacity, None);
            });
        });
        cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
    }

    #[test]
    fn a_finished_second_window_does_not_cancel_the_first_windows_animation() {
        let mut app = TestAppContext::single();
        let view = app.update(|cx| cx.new(|_| ()));
        let frame = |window: &mut gpui::Window, cx: &mut gpui::App, elapsed: Duration| {
            view.update(cx, |_, cx| {
                begin_entrance(cx.background_executor().now() - elapsed, window, cx);
                let _ = rise(div(), cx);
                cx.global::<Entrances>().0[&window.window_handle().window_id()]
                    .fading
                    .get()
            })
        };
        let first = app.add_empty_window().update(|w, cx| frame(w, cx, Duration::ZERO));
        let second = app
            .add_empty_window()
            .update(|w, cx| frame(w, cx, Duration::from_secs(2)));
        assert!(first);
        assert!(!second);
        app.update(|cx| assert!(cx.global::<Entrances>().0.is_empty()));
    }

    #[test]
    fn only_moving_surfaces_request_a_follow_up_frame() {
        let mut app = TestAppContext::single();
        let view = app.update(|cx| cx.new(|_| ()));
        let cx = app.add_empty_window();
        cx.update(|w, cx| w.simulate_next_frame(cx));
        let start = cx.update(|_, cx| cx.background_executor().now());
        for (join, callbacks) in [(false, 0), (true, 1), (true, 0)] {
            cx.update(|w, cx| {
                view.update(cx, |_, cx| {
                    begin_entrance(start, w, cx);
                    if join {
                        let _ = rise_in(div(), w, cx);
                    }
                })
            });
            cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), callbacks));
            if callbacks > 0 {
                cx.executor().advance_clock(Duration::from_millis(500));
            }
        }
    }

    #[test]
    fn one_frame_notifies_every_moving_view_in_the_same_window() {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        let views = cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            [(); 3].map(|_| {
                let view = cx.new(|_| 0usize);
                cx.observe(&view, |view, cx| view.update(cx, |hits, _| *hits += 1))
                    .detach();
                view
            })
        });
        cx.update(|w, cx| {
            for (index, view) in views.iter().enumerate() {
                view.update(cx, |_, cx| {
                    let elapsed = if index == 2 {
                        Duration::from_secs(2)
                    } else {
                        Duration::ZERO
                    };
                    begin_entrance(cx.background_executor().now() - elapsed, w, cx);
                    let _ = rise_in(div(), w, cx);
                });
            }
        });
        cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 1));
        cx.update(|_, cx| assert_eq!(views.each_ref().map(|view| *view.read(cx)), [1, 1, 0]));
    }

    #[test]
    fn interleaved_windows_keep_independent_entrance_counts() {
        let mut app = TestAppContext::single();
        let other = app.add_empty_window().update(|w, _| w.window_handle());
        app.add_empty_window().update(|window, cx| {
            let id = window.window_handle().window_id();
            let _view = cx.new(|cx| begin_entrance(Instant::now(), window, cx));
            other
                .update(cx, |_, second, cx| {
                    let _view = cx.new(|cx| begin_entrance(Instant::now(), second, cx));
                    let _ = rise_in(div(), window, cx);
                    let _ = rise_in(div(), second, cx);
                    let _ = rise_in(div(), window, cx);
                    let groups = &cx.global::<Entrances>().0;
                    assert_eq!(groups[&id].index.get(), 2);
                    assert_eq!(groups[&other.window_id()].index.get(), 1);
                })
                .unwrap();
        });
    }
}
