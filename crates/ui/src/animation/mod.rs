//! Shared visual effects applied to GPUI elements.

mod entrance;
pub(crate) mod loading;
#[cfg(test)]
mod tests;
mod toggle;

pub use entrance::{begin_entrance, rise, rise_in};
pub(crate) use toggle::toggle_phase;

use gpui::*;

/// GPUI applies opacity to each primitive. A translucent surface would reveal
/// the filled shadows beneath it, including a zero-blur outline. Fade the
/// surface first, then its outer shadows, reversing the order on exit.
pub(crate) fn fade<E: Styled>(mut element: E, t: f32) -> E {
    let t = t.clamp(0., 1.);
    if t < 1.
        && let Some(layers) = element.style().box_shadow.as_mut()
        && layers.iter().any(|layer| !layer.inset)
    {
        let phase = AnimationPhase(t);
        let strength = phase.interpolate_between_clamped(0.5..=1., 0., 1.);
        layers.retain_mut(|layer| {
            if layer.inset {
                return true;
            }
            layer.color = layer.color.opacity(strength);
            strength > 0.
        });
        return element.opacity(phase.interpolate_between_clamped(0.0..=0.5, 0., 1.));
    }
    element.opacity(t)
}

/// Allow overshoot in the vertical offset while keeping opacity in range.
pub(crate) fn fade_slide<E: Styled>(from: Pixels) -> impl Fn(E, f32) -> E {
    move |element, t| fade(element, t).top(AnimationPhase(t).interpolate(from, Pixels::ZERO))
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
