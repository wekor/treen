use gpui::*;
use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, OnceLock},
};

use super::IconName;

pub(super) struct InlineSvg {
    pub(super) bytes: Cow<'static, [u8]>,
    key: OnceLock<SharedString>,
}

impl InlineSvg {
    pub(super) fn new(bytes: Cow<'static, [u8]>) -> Self {
        Self {
            bytes,
            key: OnceLock::new(),
        }
    }

    // Transformed icons use GPUI's own data path. Only static paints need this key.
    fn key(&self) -> &SharedString {
        self.key.get_or_init(|| {
            let mut hash = DefaultHasher::new();
            self.bytes.hash(&mut hash);
            format!("treen://inline-svg/{:016x}", hash.finish()).into()
        })
    }
}

pub(super) enum Glyph {
    BuiltIn(IconName),
    Inline(Arc<InlineSvg>),
}

/// Paint an embedded glyph in an already laid out box using the shared SVG atlas.
pub(crate) fn paint_glyph(name: IconName, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window, cx: &App) {
    Glyph::BuiltIn(name).paint(bounds, color, window, cx);
}

impl Glyph {
    fn paint(&self, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window, cx: &App) {
        // GPUI looks up and rasterizes SVGs before clipping. These glyphs have no transform.
        if bounds.intersect(&window.content_mask().bounds).is_empty() {
            return;
        }

        let (key, bytes, label) = match self {
            Self::BuiltIn(name) => (SharedString::new_static(name.cache_key()), name.svg(), name.path()),
            Self::Inline(data) => (data.key().clone(), data.bytes.as_ref(), "inline SVG"),
        };
        if let Err(error) = window.paint_svg(bounds, key, Some(bytes), Default::default(), color, cx) {
            log::error!("Unable to paint {label}: {error:#}");
        }
    }
}

/// Keep GPUI's SVG layout and interactive styling, but paint static bytes with a known atlas key.
/// Svg::data would hash and copy the SVG on every frame, even after the atlas is populated.
pub(super) struct EmbeddedSvg {
    pub(super) svg: Svg,
    pub(super) glyph: Glyph,
}

impl Element for EmbeddedSvg {
    type RequestLayoutState = <Svg as Element>::RequestLayoutState;
    type PrepaintState = <Svg as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.svg)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.svg.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.svg.request_layout(id, inspector, window, cx)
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
        self.svg.prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let glyph = &self.glyph;
        self.svg.interactivity().paint(
            id,
            inspector,
            bounds,
            hitbox.as_ref(),
            window,
            cx,
            |style, window, cx| {
                if let Some(color) = style.text.color {
                    glyph.paint(bounds, color, window, cx);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Icon, IconName, Source};
    use gpui::{
        Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, Transformation, Window, div, px,
    };

    #[test]
    fn clipped_glyph_waits_until_its_first_visible_pixel() {
        struct View(Icon, Pixels);

        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .relative()
                    .overflow_hidden()
                    .size(px(24.))
                    .child(self.0.clone().absolute().left(self.1).top_0().size(px(16.)))
            }
        }

        let icon = Icon::from_svg(IconName::Save.svg());
        let Source::Svg(data) = &icon.source else {
            unreachable!()
        };
        let mut app = crate::tests::themed_app();
        let (view, cx) = app.add_window_view(|_, _| View(icon.clone(), px(24.)));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(data.key.get().is_none());
            view.update(cx, |view, cx| {
                view.1 = px(23.);
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(data.key.get().is_some());
        });
    }

    #[test]
    fn transformed_clones_skip_the_static_key_until_the_first_static_paint() {
        struct View(Icon);

        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0.clone()
            }
        }

        let icon = Icon::from_svg(IconName::Save.svg());
        let Source::Svg(data) = &icon.source else {
            unreachable!()
        };
        let mut app = crate::tests::themed_app();
        let (view, cx) = app.add_window_view(|_, _| View(icon.clone().transform(Transformation::alpha(0.5))));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(data.key.get().is_none());
            view.update(cx, |view, cx| {
                view.0 = icon.clone();
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            let first = data.key.get().expect("static paint should initialize the key");
            assert!(std::ptr::eq(first, data.key()));
        });
    }
}
