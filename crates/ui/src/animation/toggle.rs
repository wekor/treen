use std::time::Duration;

use gpui::{AnimationPhase, App, ElementId, Window};
use treen_base::Transition;
use treen_theme::ActiveTheme as _;

pub(crate) fn toggle_phase(
    id: impl Into<ElementId>,
    on: bool,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) -> AnimationPhase {
    Transition::new(duration)
        .with_easing(cx.theme().motion_tokens().easing_out)
        .phase(id, on, window, cx)
}
