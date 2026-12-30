//! A shared, spring-driven selection marker for segmented and underlined tabs.

use std::{cell::Cell, rc::Rc};

use super::{TabLayout, TabVariant};
use crate::ActiveTheme as _;
use gpui::{prelude::FluentBuilder as _, *};

// The background paints before all tab labels. Its target is the selected
// tab's padding box, whose layout ID is valid only for this draw.
pub(super) enum Indicator {
    Background {
        target: Rc<Cell<Option<LayoutId>>>,
        variant: TabVariant,
        vertical: bool,
        rtl: bool,
    },
    Target(Rc<Cell<Option<LayoutId>>>),
}

impl Indicator {
    pub(super) fn pair(layout: &TabLayout) -> Option<(Self, Self)> {
        let variant = layout.variant;
        if !matches!(variant, TabVariant::Segmented | TabVariant::Underline) {
            return None;
        }
        let target = Rc::new(Cell::new(None));
        Some((
            Self::Background {
                target: target.clone(),
                variant,
                vertical: layout.vertical,
                rtl: layout.rtl,
            },
            Self::Target(target),
        ))
    }
}

impl Element for Indicator {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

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
        let style = Style {
            position: Position::Absolute,
            inset: Edges::<Length>::zero(),
            ..Style::default()
        };
        let id = window.request_layout(style, [], cx);
        if let Self::Target(target) = self {
            target.set(Some(id));
        }
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let Self::Background {
            target,
            variant,
            vertical,
            rtl,
        } = self
        else {
            return None;
        };
        let tab = window.layout_bounds(target.get()?);
        let at = tab.origin - bounds.origin;
        let theme = cx.theme();
        let spring = || SpringAnimation::new(theme.motion_tokens().spring_move).with_epsilon(0.1);
        let highlight = if *variant == TabVariant::Underline {
            div()
                .bg(theme.primary)
                .when(!*vertical, |d| d.bottom_0().h(theme.space().s2))
                .when(*vertical, |d| {
                    d.w(theme.space().s2)
                        .when(*rtl, |d| d.left_0())
                        .when(!*rtl, |d| d.right_0())
                })
        } else {
            div()
                .when(!*vertical, |d| d.top(at.y).h(tab.size.height))
                .when(*vertical, |d| d.left(at.x).w(tab.size.width))
                .rounded(theme.radius().r8)
                .bg(theme.background)
                .shadow(vec![crate::style::soft_layer(
                    Hsla::black().opacity(if theme.is_dark() { 0.28 } else { 0.06 }),
                )])
        };
        let highlight = if *vertical {
            highlight
                .absolute()
                .h(tab.size.height)
                .with_spring("indicator-y", spring().to(at.y), |d, y| d.top(y))
                .into_any_element()
        } else {
            highlight
                .absolute()
                .with_spring("indicator-x", spring().to(at.x), |d, x| d.left(x))
                .with_spring("indicator-width", spring().to(tab.size.width), |d, width| {
                    d.map_element(|d| d.w(width))
                })
                .into_any_element()
        };
        let mut layer = div().size_full().child(highlight).into_any_element();
        layer.prepaint_as_root(bounds.origin, bounds.size.map(AvailableSpace::Definite), window, cx);
        Some(layer)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        layer: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(layer) = layer {
            layer.paint(window, cx);
        }
    }
}
