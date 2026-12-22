use std::time::{Duration, Instant};

use gpui::{AnimationPhase, App, ElementId, Interpolate, Window, linear};

/// A timed transition that can change its target while running.
///
/// Sample once per frame with a stable ID. The first sample adopts its target
/// immediately. Subsequent changes start at the current presentation value.
/// Each run keeps the duration and easing it started with. A zero duration
/// or reduced motion snaps to the latest target and clears the run.
///
/// Use GPUI's [`AnimationExt::with_spring`](gpui::AnimationExt::with_spring) for
/// motion that should carry velocity through a change of direction.
///
/// Sample during rendering. Give each item in a list a stable ID. Removing
/// the element for a frame discards its progress.
///
/// ```
/// use gpui::{App, IntoElement, Styled, Window, div, ease_in_out, px};
/// use treen_base::Transition;
/// use std::time::Duration;
///
/// fn details(open: bool, duration: Duration, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
///     let phase = Transition::new(duration)
///         .with_easing(ease_in_out)
///         .phase("details", open, window, cx);
///     div()
///         .h(phase.interpolate_between_clamped(0.0..=0.75, px(0.), px(40.)))
///         .opacity(phase.interpolate_between_clamped(0.25..=1.0, 0., 1.))
/// }
/// ```
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Transition<F = fn(f32) -> f32> {
    duration: Duration,
    easing: F,
}

impl Transition {
    /// Start with linear interpolation over the given duration.
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            easing: linear,
        }
    }
}

impl<F: Fn(f32) -> f32 + 'static> Transition<F> {
    /// Map normalized time to progress. Curves may overshoot between endpoints.
    pub fn with_easing<G: Fn(f32) -> f32 + 'static>(self, easing: G) -> Transition<G> {
        Transition {
            duration: self.duration,
            easing,
        }
    }

    /// Sample a GPUI value, such as a pixel offset, a color or a number.
    /// Use distinct IDs for independent values in the same element scope.
    /// A target unequal to itself (such as `f32::NAN`) passes through without
    /// scheduling frames. The next valid sample starts fresh.
    pub fn sample<T>(self, id: impl Into<ElementId>, target: T, window: &mut Window, cx: &mut App) -> T
    where
        T: Interpolate + Copy + PartialEq + 'static,
    {
        if !target.eq(&target) {
            return target;
        }
        self.sample_from(id.into(), target, target, |duration, _| duration, window, cx)
    }

    /// Sample one shared phase for several properties. A boolean maps to zero or one.
    /// Use [`AnimationPhase::interpolate_between_clamped`] for overlapping stages.
    pub fn phase(
        self,
        id: impl Into<ElementId>,
        target: impl Into<AnimationPhase>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnimationPhase {
        AnimationPhase(self.sample(id, target.into().0, window, cx))
    }

    /// Animate visibility from an initially hidden state, including on the first frame.
    ///
    /// On dismissal, `exit_duration` receives the configured duration and the
    /// visible fraction clamped to `0..=1`. Use `|time, _| time` for a fixed exit
    /// or `|time, shown| time.mul_f32(shown)` to shorten an interrupted entrance.
    /// A zero exit duration hides the element immediately. Keep sampling until
    /// the phase reaches zero before unmounting the element.
    pub fn visibility(
        self,
        id: impl Into<ElementId>,
        visible: bool,
        exit_duration: impl FnOnce(Duration, f32) -> Duration,
        window: &mut Window,
        cx: &mut App,
    ) -> AnimationPhase {
        let duration = |time, from: f32| {
            if visible {
                time
            } else {
                exit_duration(time, from.clamp(0., 1.))
            }
        };
        let target = AnimationPhase::from(visible);
        AnimationPhase(self.sample_from(id.into(), 0., target.0, duration, window, cx))
    }

    fn sample_from<T: Interpolate + Copy + PartialEq + 'static>(
        self,
        id: ElementId,
        initial: T,
        target: T,
        duration: impl FnOnce(Duration, T) -> Duration,
        window: &mut Window,
        cx: &mut App,
    ) -> T {
        let (value, moving) = window.with_global_id(id, |id, window| {
            window.with_element_state(id, |previous: Option<State<T>>, _| {
                let mut state = previous.unwrap_or(State {
                    target: initial,
                    run: None,
                });
                let value = state.advance(target, self, duration, cx);
                ((value, state.run.is_some()), state)
            })
        });
        if moving {
            super::request_frame(window.current_view(), window, cx);
        }
        value
    }
}

struct State<T> {
    target: T,
    run: Option<Run<T>>,
}

struct Run<T> {
    start: Instant,
    from: T,
    duration: Duration,
    // Erase the curve only when a run starts. Changing its type must not change
    // the identity of GPUI's per-element state.
    easing: Box<dyn Fn(f32) -> f32>,
}

impl<T: Interpolate + Copy + PartialEq> State<T> {
    fn advance(
        &mut self,
        target: T,
        timing: Transition<impl Fn(f32) -> f32 + 'static>,
        duration: impl FnOnce(Duration, T) -> Duration,
        cx: &App,
    ) -> T {
        if self.run.is_none() && target == self.target {
            return target;
        }
        if timing.duration.is_zero() || cx.reduce_motion() {
            self.target = target;
            self.run = None;
            return target;
        }

        // Sample the previous run before adopting the next target. A curve may
        // cross its destination early, so only elapsed time finishes a run.
        let now = cx.background_executor().now();
        let value = if let Some(run) = &self.run {
            let elapsed = now.saturating_duration_since(run.start);
            if elapsed >= run.duration {
                self.run = None;
                self.target
            } else {
                let progress = (run.easing)(elapsed.div_duration_f32(run.duration));
                T::interpolate(run.from, self.target, progress)
            }
        } else {
            self.target
        };
        if target == self.target {
            return value;
        }
        self.target = target;
        self.run = None;
        if value == target {
            return target;
        }
        let duration = duration(timing.duration, value);
        if duration.is_zero() {
            return target;
        }
        self.run = Some(Run {
            start: now,
            from: value,
            duration,
            easing: Box::new(timing.easing),
        });
        value
    }
}
