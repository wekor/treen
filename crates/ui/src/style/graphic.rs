//! Noninteractive marks. Keep the paint callback inline and do not
//! allocate a canvas, prepaint callback or style overrides for every glyph.

use gpui::*;

pub(crate) fn square(
    side: AbsoluteLength,
    margin_y: Pixels,
    paint: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl Element {
    Graphic {
        size: size(side.into(), side.into()),
        margin_y,
        shrink: 0.,
        paint,
    }
}

pub(crate) fn rectangle(
    size: Size<Length>,
    paint: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> impl Element {
    Graphic {
        size,
        margin_y: px(0.),
        shrink: 1.,
        paint,
    }
}

struct Graphic<F> {
    size: Size<Length>,
    shrink: f32,
    margin_y: Pixels,
    paint: F,
}

impl<F: Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static> Element for Graphic<F> {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        let mut style = Style {
            size: self.size,
            flex_shrink: self.shrink,
            ..Style::default()
        };
        style.margin.top = self.margin_y.into();
        style.margin.bottom = self.margin_y.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.paint)(bounds, window, cx);
    }
}
