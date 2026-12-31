//! Keep GPUI's pointer tooltip timing and placement, including inside cached views.

use gpui::*;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

// Keep the key in the builder's allocation so a plain text trigger stays small.
pub(super) struct CustomHint<F: ?Sized> {
    pub key: ElementId,
    pub build: F,
}

pub(super) type TooltipBuilder = Box<CustomHint<dyn Fn(&mut Window, &mut App) -> AnyView>>;

/// Attach a pointer hint that also follows occlusion beneath a stationary pointer.
pub fn pointer_tooltip(
    root: Stateful<Div>,
    build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> Stateful<Div> {
    // A standalone div has no prepaint hook. Pressable can read its own
    // hitbox directly and does not need this extra child.
    let source = Rc::new(OnceCell::new());
    let anchor = source.clone();
    let tracker = canvas(
        move |bounds, window, _| {
            let hit = window.insert_hitbox(bounds, HitboxBehavior::Normal).id;
            let current = window.with_global_id("pointer-tooltip".into(), PointerSource::stored);
            current.track(Some(hit));
            let _ = anchor.set(current);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();
    root.child(tracker).tooltip(move |window, cx| {
        let content = build(window, cx);
        match source.get() {
            Some(source) => source.wrap(content, cx),
            None => content,
        }
    })
}

// The delayed builder can outlive the frame that scheduled it. Keep the
// current hitbox in the trigger's element state, scoped to this window.
#[derive(Clone, Default)]
pub(super) struct PointerSource(Rc<Cell<Option<HitboxId>>>);

impl PointerSource {
    pub(super) fn stored(id: &GlobalElementId, window: &mut Window) -> Self {
        window.with_element_state(id, |last: Option<Self>, _| {
            let current = last.unwrap_or_default();
            (current.clone(), current)
        })
    }

    pub(super) fn track(&self, hit: Option<HitboxId>) {
        self.0.set(hit);
    }

    pub(super) fn wrap(&self, content: AnyView, cx: &mut App) -> AnyView {
        cx.new(|_| PointerHint {
            hit: self.0.clone(),
            content,
        })
        .into()
    }
}

struct PointerHint {
    hit: Rc<Cell<Option<HitboxId>>>,
    content: AnyView,
}

impl Render for PointerHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        HintContent {
            hit: self.hit.get(),
            child: self.content.clone().into_any_element(),
            batch: false,
        }
        .into_any()
    }
}

pub(super) struct HintContent {
    pub hit: Option<HitboxId>,
    pub child: AnyElement,
    pub batch: bool,
}

impl Element for HintContent {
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // GPUI 0.3 checks only source bounds during tooltip prepaint. The
        // completed hit test is available here, even on replay of the trigger.
        if self.hit.is_some_and(|hit| hit.is_hovered(window)) {
            // Treat the text bubble as a single surface in the bounds tree.
            // Arbitrary content may depend on overlapping paint order.
            if self.batch {
                window.paint_layer(|window| self.child.paint(window, cx));
            } else {
                self.child.paint(window, cx);
            }
        }
    }
}
