use std::{
    cell::{RefCell, RefMut},
    rc::Rc,
};

use gpui::*;

use crate::IconName;

// Svg::data hashes and copies the bytes. Keep one loader per app, replacing
// it when the theme changes the rotation. GPUI animates each painted sprite.
struct CachedLoader {
    rotation: TimedTransformation,
    svg: Rc<RefCell<Svg>>,
}

impl Global for CachedLoader {}

impl CachedLoader {
    fn shared(rotation: TimedTransformation, cx: &mut App) -> Rc<RefCell<Svg>> {
        if let Some(loader) = cx.try_global::<Self>()
            && loader.rotation == rotation
        {
            return loader.svg.clone();
        }

        let svg = svg()
            .data(IconName::Loader.svg())
            .flex_shrink_0()
            .with_timed_transformation(rotation);
        let svg = Rc::new(RefCell::new(svg));
        cx.set_global(Self {
            rotation,
            svg: svg.clone(),
        });
        svg
    }
}

pub(super) struct AnimatedLoader {
    svg: Rc<RefCell<Svg>>,
    side: AbsoluteLength,
    color: Hsla,
}

impl AnimatedLoader {
    pub(super) fn new(side: AbsoluteLength, color: Hsla, rotation: TimedTransformation, cx: &mut App) -> Self {
        Self {
            svg: CachedLoader::shared(rotation, cx),
            side,
            color,
        }
    }

    // Only share a noninteractive leaf. GPUI visits siblings between phases,
    // so restore this instance's style on every borrow. The parent owns its ID.
    fn configured(&self) -> RefMut<'_, Svg> {
        let mut svg = self.svg.borrow_mut();
        let style = svg.style();
        style.size.width = Some(self.side.into());
        style.size.height = Some(self.side.into());
        style.text.color = Some(self.color);
        svg
    }
}

impl Element for AnimatedLoader {
    type RequestLayoutState = <Svg as Element>::RequestLayoutState;
    type PrepaintState = <Svg as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.configured().request_layout(id, inspector, window, cx)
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
        self.configured().prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.configured()
            .paint(id, inspector, bounds, layout, hitbox, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{AnimatedLoader, CachedLoader};
    use crate::{ActiveTheme as _, spinner::rotation, tests::themed_app};
    use gpui::{Styled, px};
    use std::rc::Rc;

    #[test]
    fn shared_loaders_restore_sibling_styles_between_phases() {
        themed_app().update(|cx| {
            let rotation = rotation(cx).unwrap();
            let small = AnimatedLoader::new(px(12.).into(), cx.theme().foreground, rotation, cx);
            let large = AnimatedLoader::new(px(29.).into(), cx.theme().muted_foreground, rotation, cx);
            assert_ne!(small.color, large.color);
            assert!(Rc::ptr_eq(&small.svg, &large.svg));

            for loader in [&small, &large, &small] {
                let mut svg = loader.configured();
                let style = svg.style();
                assert_eq!(style.size.width, Some(loader.side.into()));
                assert_eq!(style.size.height, Some(loader.side.into()));
                assert_eq!(style.text.color, Some(loader.color));
            }
        });
    }

    #[test]
    fn changing_the_theme_period_replaces_the_cached_loader() {
        themed_app().update(|cx| {
            let original = Rc::downgrade(&CachedLoader::shared(rotation(cx).unwrap(), cx));
            assert!(original.upgrade().is_some());

            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.loading.spinner = std::time::Duration::from_millis(460);
            config.resolve().unwrap().install(cx);
            let next = rotation(cx).unwrap();
            let current = CachedLoader::shared(next, cx);
            assert!(original.upgrade().is_none());
            assert!(Rc::ptr_eq(&current, &CachedLoader::shared(next, cx)));
        });
    }
}
