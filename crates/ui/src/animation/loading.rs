//! Loading loops sample time during layout and request another frame once the clip is known.

use std::time::Duration;

use gpui::*;

pub(crate) fn phase(elapsed: Duration, period: Duration) -> f32 {
    let period = period.as_nanos();
    (elapsed.as_nanos() % period) as f32 / period as f32
}

pub(crate) fn visible(bounds: Bounds<Pixels>, window: &Window) -> bool {
    !bounds.intersect(&window.content_mask().bounds).is_empty()
}

pub(crate) fn request_frame(window: &Window, cx: &mut App) {
    if !cx.reduce_motion() {
        treen_base::motion::request_frame(window.current_view(), window, cx);
    }
}

/// Observe the painted bounds of a decorative div without adding a layout child.
pub(crate) struct Surface(pub Div);

impl Element for Surface {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        state: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let style = self.0.style();
        if visible(bounds, window) && style.visibility != Some(Visibility::Hidden) && style.opacity != Some(0.) {
            request_frame(window, cx);
        }
        self.0.paint(id, inspector, bounds, layout, state, window, cx);
    }
}
