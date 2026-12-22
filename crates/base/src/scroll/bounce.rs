//! GPUI owns scrolling. On macOS a precise gesture can also pull the contents past a vertical edge.
//! Only the visual offset springs back, so the handle and the thumb stay in their normal range.

use super::ScrollTarget;
use gpui::*;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// Clip a scrolling element to its own viewport and apply the platform's vertical edge feedback.
/// Wrap the tracked element only. Its scrollbar belongs outside the moving content.
pub fn scroll_bounce(
    id: impl Into<ElementId>,
    handle: impl Into<ScrollTarget>,
    child: impl IntoElement,
) -> impl IntoElement {
    Bounce {
        id: id.into(),
        handle: handle.into(),
        child: child.into_any_element(),
    }
}

struct Bounce {
    id: ElementId,
    handle: ScrollTarget,
    child: AnyElement,
}

#[derive(Clone, Copy, Default)]
struct Stretch {
    distance: f32,
    release: Option<Instant>,
}

impl Stretch {
    fn sample(&mut self, now: Instant) -> f32 {
        let Some(start) = self.release else { return 0. };
        // Sample a critically damped spring from rest at release, even after skipped frames.
        const OMEGA: f32 = 12.5;
        const RETURN: SpringConfig = SpringConfig::new(OMEGA * OMEGA, 2. * OMEGA, 1.);
        let initial = SpringState {
            position: self.distance,
            velocity: 0.,
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        let offset = RETURN.step(initial, 0., elapsed).position;
        if offset.abs() < 0.1 {
            *self = Self::default();
            return 0.;
        }
        offset
    }

    fn pull(&mut self, overflow: Pixels, now: Instant) {
        let offset = self.sample(now);
        self.distance = (offset + overflow.as_f32() * 0.075).clamp(-36., 36.);
        // Some pointing devices never send an explicit Ended event.
        self.release = Some(now + Duration::from_millis(48));
    }
}

impl Element for Bounce {
    type RequestLayoutState = ();
    type PrepaintState = (Hitbox, Rc<Cell<Stretch>>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let state = window.with_element_state(
            id.expect("Bounce always supplies an element ID"),
            |state: Option<Rc<Cell<Stretch>>>, _| {
                let state = state.unwrap_or_default();
                (state.clone(), state)
            },
        );
        let mut stretch = state.get();
        if cx.reduce_motion() || self.handle.max_offset().y <= px(0.) {
            stretch = Stretch::default();
        }
        let offset = stretch.sample(cx.background_executor().now());
        state.set(stretch);
        if offset != 0. {
            crate::motion::request_frame(window.current_view(), window, cx);
        }
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.with_element_offset(point(px(0.), px(offset)), |window| self.child.prepaint(window, cx));
        });
        (hitbox, state)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        (hitbox, state): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let handle = self.handle.clone();
        let state = state.clone();
        let id = hitbox.id;
        let view = window.current_view();
        let mut before = px(0.);
        // Observe the delta before GPUI applies it, then consume just the unspent part after the child.
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if !id.should_handle_scroll(window) {
                return;
            }
            if phase.capture() {
                before = handle.offset().y;
                return;
            }
            let limit = handle.max_offset().y;
            if limit <= px(0.) {
                return;
            }
            let dy = match &handle {
                // Div and UniformList apply GPUI's axis lock now and clamp only at prepaint.
                ScrollTarget::Element(scroll) => scroll.offset().y - before,
                // List already clamped its offset, so the handle no longer includes overscroll.
                ScrollTarget::List(_) => {
                    let delta = event.delta.pixel_delta(window.line_height());
                    if delta.y.abs() < delta.x.abs() {
                        return;
                    }
                    delta.y
                }
            };
            let start = before.clamp(-limit, px(0.));
            let end = start + dy;
            let spent = end.clamp(-limit, px(0.)) - start;
            let overflow = dy - spent;
            if spent != px(0.) {
                cx.stop_propagation();
            }
            if !cfg!(target_os = "macos") || cx.reduce_motion() || !event.delta.precise() {
                return;
            }
            let mut stretch = state.get();
            let now = cx.background_executor().now();
            if matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                if stretch.release.is_some_and(|at| at > now) {
                    stretch.release = Some(now);
                }
            } else if overflow.abs() > px(0.01) {
                stretch.pull(overflow, now);
                cx.stop_propagation();
            } else if spent != px(0.) && stretch.release.is_some() {
                stretch = Stretch::default();
            } else {
                return;
            }
            state.set(stretch);
            cx.notify(view);
        });
        window.with_content_mask(Some(ContentMask { bounds }), |window| self.child.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, Stretch, px};

    #[test]
    fn a_new_pull_starts_at_the_visible_offset_on_either_edge() {
        let start = Instant::now();
        for sign in [-1., 1.] {
            let mut stretch = Stretch::default();
            stretch.pull(px(sign * 160.), start);
            let release = start + Duration::from_millis(48);
            assert_eq!(stretch.sample(release), sign * 12.);
            // One time constant into a critically damped return from rest.
            let now = release + Duration::from_millis(80);
            let expected = sign * 24. / std::f32::consts::E;
            assert!((stretch.sample(now) - expected).abs() < 0.00001);
            stretch.pull(px(sign * 40.), now);
            assert!((stretch.sample(now) - (expected + sign * 3.)).abs() < 0.00001);
            assert_eq!(stretch.sample(now + Duration::from_secs(1)), 0.);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn overscroll_requests_frames_only_while_visible_and_motion_is_enabled() {
        use gpui::{
            Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollDelta, ScrollEvent,
            ScrollHandle, StatefulInteractiveElement as _, Styled as _, TestAppContext, TouchPhase, Window, div, point,
        };

        struct View(ScrollHandle);
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let area = div()
                    .id("viewport")
                    .size(px(80.))
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.0)
                    .child(div().h(px(300.)));
                super::scroll_bounce("bounce", &self.0, area)
            }
        }

        let mut app = TestAppContext::single();
        let handle = ScrollHandle::new();
        let (_, cx) = app.add_window_view(|_, _| View(handle.clone()));
        let draw = |w: &mut Window, cx: &mut gpui::App| {
            w.simulate_next_frame(cx);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(handle.offset().y, px(0.));
            (handle.bounds().top(), w.simulate_next_frame(cx))
        };
        let rest = cx.update(draw);
        assert_eq!(rest.1, 0);
        // Near the end of a horizontal swipe the last few pixels may be entirely vertical.
        cx.update(|w, cx| {
            use gpui::InputEvent as _;
            for (phase, dx, dy) in [(TouchPhase::Started, -48., 2.), (TouchPhase::Moved, 0., 4.)] {
                w.dispatch_event(
                    ScrollEvent {
                        position: handle.bounds().center(),
                        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                        touch_phase: phase,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            }
        });
        assert_eq!(cx.update(draw), rest);
        for reduce in [false, true] {
            cx.simulate_event(ScrollEvent {
                position: handle.bounds().center(),
                delta: ScrollDelta::Pixels(point(px(0.), px(160.))),
                touch_phase: TouchPhase::Started,
                ..Default::default()
            });
            assert_eq!(cx.update(draw), (rest.0 + px(12.), 1));
            if reduce {
                cx.update(|_, cx| cx.set_reduce_motion(true));
            } else {
                cx.executor().advance_clock(Duration::from_secs(1));
            }
            assert_eq!(cx.update(draw), rest);
        }
    }

    #[test]
    fn pull_is_bounded_and_returns_to_rest_without_an_end_event() {
        let start = Instant::now();
        let mut stretch = Stretch::default();
        stretch.pull(px(2000.), start);
        assert_eq!(stretch.sample(start), 36.);
        let middle = stretch.sample(start + Duration::from_millis(180));
        assert!(middle > 0. && middle < 36.);
        assert_eq!(stretch.sample(start + Duration::from_secs(1)), 0.);
        assert!(stretch.release.is_none());
    }
}
