//! An optional GPUI view boundary around a lazy chart builder.

use super::plot::{Guide, Inspection};
use gpui::*;
use std::cell::RefCell;
use std::rc::Rc;

// A panel lends its overlay list to its descendants only during a fresh paint.
// Replayed panels paint just these guides, outside GPUI's cached scene range.
#[derive(Default)]
struct Capture(RefCell<Option<(EntityId, EntityId, Vec<Guide>)>>);
impl Global for Capture {}

struct PanelLayout {
    panel: EntityId,
    parent: EntityId,
    overlays: Vec<Inspection>,
    size: Size<Pixels>,
}

#[derive(Default)]
struct InspectScope(RefCell<Option<PanelLayout>>);
impl Global for InspectScope {}

pub(super) fn overlay_owner(panel: EntityId, cx: &App) -> Option<EntityId> {
    let scope = cx.try_global::<InspectScope>()?.0.borrow();
    let layout = scope.as_ref()?;
    (layout.panel == panel).then_some(layout.parent)
}
pub(super) fn panel_size(panel: EntityId, cx: &App) -> Option<Size<Pixels>> {
    let scope = cx.try_global::<InspectScope>()?.0.borrow();
    let layout = scope.as_ref()?;
    (layout.panel == panel).then_some(layout.size)
}
pub(super) fn inspect(overlay: Inspection, cx: &App) {
    cx.global::<InspectScope>()
        .0
        .borrow_mut()
        .as_mut()
        .unwrap()
        .overlays
        .push(overlay);
}

pub(super) fn capture(guide: &Guide, panel: EntityId, cx: &App) -> Option<EntityId> {
    let mut scope = cx.try_global::<Capture>()?.0.borrow_mut();
    let (id, parent, guides) = scope.as_mut()?;
    if *id != panel {
        return None;
    }
    guides.push(guide.clone());
    Some(*parent)
}

#[derive(Default)]
struct PanelPaint {
    hovered: bool,
    guides: Vec<Guide>,
}

use crate::ActiveTheme as _;

type Build<T> = Box<dyn Fn(&T, &App) -> AnyElement>;

struct Panel<T> {
    data: T,
    build: Build<T>,
}

impl<T: 'static> Render for Panel<T> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.build)(&self.data, cx)
    }
}

/// A persistent chart that GPUI can skip when a sibling's cursor moves.
///
/// Create one per panel and keep it in the host. Build the entire chart inside
/// the callback so a cache hit also skips reading rows. Pass changing inputs in
/// the data and call [`Self::set_data`] when they change. Treen theme and locale
/// switches refresh windows, so read theme colors and translations in the callback.
///
/// GPUI uses the view's layout size without measuring its contents. The default
/// is full width by 240 px. For a different size, size the view and use
/// `.size_full()` on the chart. Apply visual styling to the chart itself.
/// While a screen reader is active, each frame rebuilds the accessibility tree
/// and the panel renders normally.
///
/// ```no_run
/// use gpui::{App, IntoElement, ParentElement, Styled, div, px};
/// use treen_ui::{ChartView, LineChart};
///
/// # fn example(cx: &mut App) {
/// let visits = ChartView::new(vec![2, 5, 3], |rows, _| {
///     LineChart::new("visits", rows)
///         .series("Visits", |n| **n)
///         .size_full()
///         .into_any_element()
/// }, cx);
/// // In the host's render method:
/// let page = div().child(visits.clone().h(px(180.)));
/// // On a data update:
/// visits.set_data(vec![2, 5, 7], cx);
/// # }
/// ```
#[derive(IntoElement)]
pub struct ChartView<T: 'static> {
    panel: Entity<Panel<T>>,
    style: StyleRefinement,
}

impl<T: 'static> ChartView<T> {
    /// Keep the data and builder together for the lifetime of this view.
    #[inline]
    pub fn new(data: T, build: impl Fn(&T, &App) -> AnyElement + 'static, cx: &mut App) -> Self {
        if !cx.has_global::<Capture>() {
            cx.set_global(Capture::default());
            cx.set_global(InspectScope::default());
        }
        Self {
            panel: cx.new(|_| Panel {
                data,
                build: Box::new(build),
            }),
            style: StyleRefinement::default().w_full(),
        }
    }

    /// Replace the input and invalidate just this panel, preserving its cursor.
    pub fn set_data(&self, data: T, cx: &mut App) {
        self.panel.update(cx, |panel, cx| {
            panel.data = data;
            cx.notify();
        });
    }
}

// A clone shares the GPUI entity, even when the host's rows are not Clone.
impl<T: 'static> Clone for ChartView<T> {
    fn clone(&self) -> Self {
        Self {
            panel: self.panel.clone(),
            style: self.style.clone(),
        }
    }
}

impl<T: 'static> Styled for ChartView<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: 'static> RenderOnce for ChartView<T> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.style.size.height.is_none() {
            self.style = self.style.h(cx.theme().metrics().chart_height);
        }
        // GPUI 0.3 does not replay accessibility nodes from a cached view.
        if window.is_a11y_active() || window.is_inspector_picking(cx) {
            let mut slot = div();
            *slot.style() = self.style;
            return slot.child(self.panel).into_any_element();
        }

        CachedPanel {
            id: self.panel.entity_id(),
            view: self.panel.cached(self.style),
        }
        .into_any()
    }
}

// A stationary pointer can lose or regain hover when an overlay changes. Check
// the hit test outside GPUI's replayed paint range, without another layout box.
struct CachedPanel<T: 'static> {
    id: EntityId,
    view: ViewElement<Entity<Panel<T>>>,
}

impl<T: 'static> Element for CachedPanel<T> {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = (Option<HitboxId>, Option<AnyElement>, Option<Rc<[Inspection]>>);

    fn id(&self) -> Option<ElementId> {
        self.view.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.view.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.view.request_layout(id, inspector, window, cx)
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
        // This extra hitbox is only for occlusion under a stationary pointer.
        // Moving the panel itself changes GPUI's cache key.
        let hitbox = bounds
            .contains(&window.mouse_position())
            .then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal).id);
        let scope = PanelLayout {
            panel: self.id,
            parent: window.current_view(),
            overlays: Vec::new(),
            size: bounds.size,
        };
        let previous = cx.global::<InspectScope>().0.replace(Some(scope));
        let content = self.view.prepaint(id, inspector, bounds, layout, window, cx);
        let fresh = cx.global::<InspectScope>().0.replace(previous).unwrap().overlays;
        // Keep the data readout outside both of GPUI's replayed ranges. A frame
        // with a screen reader bypasses this wrapper entirely.
        let overlays = window.with_element_state(id.unwrap(), |old: Option<Option<Rc<[Inspection]>>>, _| {
            let overlays = if content.is_some() {
                (!fresh.is_empty()).then(|| Rc::from(fresh))
            } else {
                old.flatten()
            };
            (overlays.clone(), overlays)
        });
        for overlay in overlays.as_deref().unwrap_or_default() {
            overlay.prepaint(window, cx);
        }
        (hitbox, content, overlays)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        (hitbox, content, overlays): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_state(
            id.expect("Chart panels have a view ID"),
            |state: Option<PanelPaint>, window| {
                let mut state = state.unwrap_or_default();
                let fresh = content.is_some();
                if let Some(hitbox) = hitbox {
                    let hovered = hitbox.is_hovered(window);
                    if !fresh
                        && state.hovered != hovered
                        && (!hovered
                            || !overlays
                                .as_deref()
                                .unwrap_or_default()
                                .iter()
                                .any(|o| o.active(cx).is_some()))
                    {
                        let panel = self.id;
                        cx.defer(move |cx| cx.notify(panel));
                    }
                    state.hovered = hovered;
                }
                let previous = if fresh {
                    state.guides.clear();
                    let capture = (self.id, window.current_view(), std::mem::take(&mut state.guides));
                    cx.global::<Capture>().0.replace(Some(capture))
                } else {
                    None
                };
                self.view.paint(id, inspector, bounds, layout, content, window, cx);
                if fresh {
                    state.guides = cx.global::<Capture>().0.replace(previous).unwrap().2;
                }
                for guide in &state.guides {
                    guide.paint(window, cx);
                }
                for overlay in overlays.as_deref().unwrap_or_default() {
                    overlay.paint(window, cx);
                }
                ((), state)
            },
        );
    }
}
