//! Shared visual effects applied to GPUI elements.

mod entrance;
#[cfg(test)]
mod tests;
mod toggle;

pub use entrance::{begin_entrance, rise, rise_in};
pub(crate) use toggle::toggle_phase;

use gpui::*;

/// Allow overshoot in the vertical offset while keeping opacity in range.
pub(crate) fn fade_slide<E: Styled>(from: Pixels) -> impl Fn(E, f32) -> E {
    move |element, t| {
        element
            .opacity(t.clamp(0., 1.))
            .top(AnimationPhase(t).interpolate(from, Pixels::ZERO))
    }
}

/// Show just the final frame when reduced motion is enabled, including for looping animations.
///
/// The frame receives exactly 1.0, bypassing easing. Use [`AnimationExt::with_animation`]
/// for GPUI's default behavior, which applies easing and parks loops at the start.
pub fn animated<E: IntoElement + 'static>(
    e: E,
    id: impl Into<ElementId>,
    animation: Animation,
    cx: &App,
    frame: impl Fn(E, f32) -> E + 'static,
) -> AnyElement {
    if cx.reduce_motion() {
        frame(e, 1.).into_any_element()
    } else {
        e.with_animation(id, animation, frame).into_any_element()
    }
}
