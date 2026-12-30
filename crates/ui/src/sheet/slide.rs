use super::SheetSide;
use gpui::*;

/// Reuse the panel's layout node. Its resolved size includes percentage
/// widths and content-height sheets. Move hit testing and paint together.
pub(super) struct Slide {
    pub panel: AnyElement,
    pub side: SheetSide,
    pub shown: f32,
}

impl Element for Slide {
    type RequestLayoutState = ();
    type PrepaintState = Option<ContentMask<Pixels>>;

    fn id(&self) -> Option<ElementId> {
        None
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
        (self.panel.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let size = bounds.size;
        let offset = match self.side {
            SheetSide::Left => point(-size.width, px(0.)),
            SheetSide::Right => point(size.width, px(0.)),
            SheetSide::Top => point(px(0.), -size.height),
            SheetSide::Bottom => point(px(0.), size.height),
        } * (1. - self.shown);
        // A top sheet slides out from under the client-side title bar.
        let clip = (self.side == SheetSide::Top && bounds.top() > px(0.)).then(|| ContentMask {
            bounds: Bounds::from_corners(point(px(0.), bounds.top()), window.viewport_size().into()),
        });
        window.with_content_mask(clip, |window| {
            window.with_element_offset(offset, |window| self.panel.prepaint(window, cx));
        });
        clip
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        clip: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(*clip, |window| self.panel.paint(window, cx));
    }
}
