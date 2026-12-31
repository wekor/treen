//! A drag across read-only labels stores two UTF-8 endpoints in paint order.

use super::{Anchor, Layout, TextSelection};
use gpui::*;
use hashbrown::HashMap;
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::{Rc, Weak},
};

const SCOPE: &str = "treen-selection-scope";

impl TextSelection {
    /// Give a panel its own selection scope within the current window.
    #[doc(hidden)]
    pub fn scope_id(id: impl Into<ElementId>) -> ElementId {
        (id.into(), SCOPE).into()
    }
}

// Panels mark their GPUI ID with a named child. Capture the nearest
// panel's full path once, including any ancestors that disambiguate it.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Scope(Option<Rc<[ElementId]>>);

impl Scope {
    pub(super) fn from_path(path: &GlobalElementId) -> Self {
        let end = path
            .iter()
            .rposition(|id| matches!(id, ElementId::NamedChild(_, label) if label == SCOPE));
        Self(end.map(|i| Rc::from(&path[..=i])))
    }
}

#[derive(Default)]
struct Windows(HashMap<WindowId, Weak<Blocks>>);

impl Global for Windows {}

#[derive(Default)]
pub(super) struct Blocks {
    members: RefCell<HashMap<EntityId, WeakEntity<TextSelection>>>,
    order: Cell<usize>,
    pub(super) tab: RefCell<Weak<RefCell<super::TabStop>>>,
    pub(super) listener_view: Cell<Option<EntityId>>,
    pub(super) anchor: Cell<Option<Anchor>>,
    pub(super) dragging: Cell<bool>,
    span: RefCell<Option<Span>>,
    pub(super) scroll: Cell<Option<super::scroll::EdgeScroll>>,
}

pub(super) struct Placement {
    pub layout: Layout,
    pub hitbox: Hitbox,
}

impl Placement {
    pub(super) fn mask(&self) -> Bounds<Pixels> {
        self.hitbox.content_mask.bounds
    }

    fn visible(&self) -> Bounds<Pixels> {
        self.hitbox.bounds.intersect(&self.mask())
    }

    pub(super) fn index_at(&self, mut position: Point<Pixels>, text: &str, nearest: bool) -> usize {
        // Dragging beyond the viewport speeds up scrolling without selecting
        // lines the user hasn't seen yet.
        let mask = self.mask();
        if self.hitbox.top() < mask.top() {
            position.y = position.y.max(mask.top());
        }
        if self.hitbox.bottom() > mask.bottom() {
            position.y = position.y.min(mask.bottom() - px(0.5));
        }
        self.layout.index_at(position, text, nearest)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Endpoint {
    order: usize,
    byte: usize,
}

struct Span {
    scope: Scope,
    start: Endpoint,
    end: Endpoint,
    owner: FocusHandle,
    menu: Option<WeakFocusHandle>,
}

impl Span {
    fn range(&self, block: &TextSelection) -> Option<Range<usize>> {
        let order = block.order.get();
        if !(self.start.order..=self.end.order).contains(&order) || block.truncated || self.scope != block.scope {
            return None;
        }
        let start = if self.start.order == order { self.start.byte } else { 0 };
        let end = if self.end.order == order {
            self.end.byte
        } else {
            block.doc.text.len()
        };
        Some(start..end)
    }

    fn menu_focused(&self, window: &Window) -> bool {
        self.menu
            .as_ref()
            .and_then(WeakFocusHandle::upgrade)
            .is_some_and(|menu| menu.is_focused(window))
    }
}

impl Blocks {
    pub(super) fn register(window: &Window, cx: &mut Context<TextSelection>) -> Rc<Self> {
        if !cx.has_global::<Windows>() {
            cx.on_window_closed(|cx, id| {
                cx.global_mut::<Windows>().0.remove(&id);
            })
            .detach();
        }
        let slot = cx
            .default_global::<Windows>()
            .0
            .entry(window.window_handle().window_id())
            .or_default();
        let blocks = slot.upgrade().unwrap_or_else(|| {
            let blocks = Rc::new(Self::default());
            *slot = Rc::downgrade(&blocks);
            blocks
        });
        blocks.members.borrow_mut().insert(cx.entity_id(), cx.weak_entity());
        blocks
    }

    fn window(window: &Window, cx: &App) -> Option<Rc<Self>> {
        cx.try_global::<Windows>()?
            .0
            .get(&window.window_handle().window_id())?
            .upgrade()
    }

    fn member(&self, id: EntityId) -> Option<Entity<TextSelection>> {
        self.members.borrow().get(&id)?.upgrade()
    }

    pub(super) fn dragged(window: &Window, cx: &App) -> Option<Entity<TextSelection>> {
        let blocks = Self::window(window, cx)?;
        if !blocks.dragging.get() {
            return None;
        }
        blocks.member(blocks.anchor.get()?.id)
    }

    pub(super) fn cancel_drag(window: &Window, cx: &App) {
        if let Some(blocks) = Self::window(window, cx)
            && blocks.dragging.get()
        {
            blocks.end_drag();
        }
    }

    pub(super) fn end_drag(&self) {
        self.dragging.set(false);
        self.scroll.set(None);
    }

    pub(super) fn anchored_at(&self, block: &TextSelection) -> bool {
        self.anchor.get().is_some_and(|a| a.id == block.id)
    }

    pub(super) fn dragging_from(&self, block: &TextSelection) -> bool {
        self.dragging.get() && self.anchored_at(block)
    }

    pub(super) fn forget(&self, block: &TextSelection) {
        if self.anchored_at(block) {
            self.anchor.set(None);
            self.end_drag();
        }
    }

    pub(super) fn extension(&self, target: &TextSelection, window: &Window, cx: &App) -> Option<Entity<TextSelection>> {
        if target.truncated {
            return None;
        }
        let entity = self.member(self.anchor.get()?.id)?;
        let block = entity.read(cx);
        (block.scope == target.scope
            && block.order.get() != 0
            && block.focus.is_focused(window)
            && block.focus.is_rendered(window))
        .then_some(entity)
    }

    pub(super) fn unregister(&self, block: &TextSelection) {
        self.members.borrow_mut().remove(&block.id);
        self.invalidate(block);
    }

    // GPUI dispatches capture listeners in paint order, including cached views.
    // Freeze that order for the duration of a drag, even if text reflows.
    pub(super) fn capture(&self, block: &TextSelection, extend: bool, window: &mut Window) {
        // The click that activates Copy belongs to the open menu.
        if self.span.borrow().as_ref().is_some_and(|s| s.menu_focused(window)) {
            return;
        }
        if self.dragging.get() {
            self.end_drag();
        }
        if !extend {
            self.anchor.set(None);
        }
        self.clear(window);
        // Keep the order of rows outside the viewport. They can scroll into view.
        if block.truncated || block.placement.borrow().as_ref().is_none_or(|p| p.mask().is_empty()) {
            block.order.set(0);
            return;
        }
        let order = self.order.get() + 1;
        self.order.set(order);
        block.order.set(order);
    }

    pub(super) fn range(&self, block: &TextSelection) -> Option<Range<usize>> {
        self.span.borrow().as_ref()?.range(block)
    }

    pub(super) fn invalidate(&self, block: &TextSelection) -> bool {
        self.forget(block);
        self.span
            .borrow_mut()
            .take_if(|span| span.range(block).is_some())
            .is_some()
    }

    pub(super) fn clear(&self, window: &mut Window) {
        if self.span.take().is_some() {
            window.refresh();
        }
    }

    pub(super) fn clear_unfocused(&self, window: &Window) -> bool {
        self.span
            .borrow_mut()
            .take_if(|s| !s.owner.is_focused(window) && !s.menu_focused(window))
            .is_some()
    }

    pub(super) fn menu(&self, block: &TextSelection, menu: &FocusHandle) {
        if let Some(span) = self.span.borrow_mut().as_mut()
            && span.range(block).is_some()
        {
            span.owner = block.focus.clone();
            span.menu = Some(menu.downgrade());
        }
    }

    pub(super) fn hovered(&self, window: &Window, cx: &App) -> bool {
        let span = self.span.borrow();
        let Some(span) = span.as_ref() else { return false };
        self.members
            .borrow()
            .values()
            .filter_map(WeakEntity::upgrade)
            .any(|entity| {
                let block = entity.read(cx);
                span.range(block).is_some()
                    && block
                        .placement
                        .borrow()
                        .as_ref()
                        .is_some_and(|p| p.hitbox.is_hovered(window))
            })
    }

    // A tight clip around a label may not be the scroll viewport. Look for the
    // closest enclosing edge that actually hides selectable text in this direction.
    pub(super) fn scroll_edge(
        &self,
        anchor: &TextSelection,
        mask: Bounds<Pixels>,
        down: bool,
        cx: &App,
    ) -> Option<(Pixels, Pixels)> {
        let mut nearest = None;
        for entity in self.members.borrow().values().filter_map(WeakEntity::upgrade) {
            let block = if entity.entity_id() == anchor.id {
                anchor
            } else {
                entity.read(cx)
            };
            if block.order.get() == 0 || block.truncated || block.scope != anchor.scope {
                continue;
            }
            let placement = block.placement.borrow();
            let Some(p) = placement.as_ref() else { continue };
            let clip = p.mask();
            if !clip.intersects(&mask) {
                continue;
            }
            let (edge, hidden) = if down {
                (clip.bottom(), p.hitbox.bottom() - clip.bottom())
            } else {
                (clip.top(), clip.top() - p.hitbox.top())
            };
            if hidden <= px(0.) || (down && edge < mask.bottom()) || (!down && edge > mask.top()) {
                continue;
            }
            // Limit the last wheel step to the remaining text. This avoids
            // overscrolling a nested view or pulling on its elastic edge.
            match &mut nearest {
                Some((y, limit)) if *y == edge => *limit = hidden.max(*limit),
                Some((y, _)) if (down && *y < edge) || (!down && *y > edge) => {}
                _ => nearest = Some((edge, hidden)),
            }
        }
        nearest
    }

    fn target(
        &self,
        block: &TextSelection,
        anchor: Anchor,
        position: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<Endpoint> {
        // In a gap prefer a block on the same row, then the closest horizontal edge.
        let distance = |b: Bounds<Pixels>| {
            let dy = (b.top() - position.y).max(position.y - b.bottom()).max(px(0.));
            let dx = (b.left() - position.x).max(position.x - b.right()).max(px(0.));
            (dy, dx)
        };
        let own = block.placement.borrow().as_ref()?.visible();
        if !own.is_empty() && own.contains(&position) {
            return None;
        }
        let mut nearest = (!own.is_empty()).then(|| distance(own));
        let mut target = None;
        for entity in self.members.borrow().values().filter_map(WeakEntity::upgrade) {
            // The anchor is already borrowed for the pointer update.
            if entity.entity_id() == block.id {
                continue;
            }
            let other = entity.read(cx);
            let placement = other.placement.borrow();
            let Some(p) = placement.as_ref() else { continue };
            let visible = p.visible();
            if other.order.get() == 0 || other.truncated || visible.is_empty() || other.scope != block.scope {
                continue;
            }
            let d = distance(visible);
            if nearest.is_none_or(|best| d < best)
                && other.focus.is_rendered(window)
                // A keyboard Copy during a drag suppresses hover until the next mouse move.
                && (!visible.contains(&position) || p.hitbox.is_hovered(window) || p.hitbox.is_hovered_at(position, window))
            {
                nearest = Some(d);
                target = Some(other);
                if d == (px(0.), px(0.)) {
                    break;
                }
            }
        }
        let other = target?;
        let hit = other.hit(position, anchor.unit)?;
        let order = other.order.get();
        Some(Endpoint {
            order,
            byte: if order < block.order.get() {
                hit.anchor
            } else {
                hit.head
            },
        })
    }

    pub(super) fn extend(
        &self,
        block: &TextSelection,
        origin: Anchor,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &App,
    ) -> bool {
        let Some(head) = self.target(block, origin, position, window, cx) else {
            self.clear(window);
            return false;
        };
        let order = block.order.get();
        let anchor = Endpoint {
            order,
            byte: if head.order < order {
                origin.initial.head
            } else {
                origin.initial.anchor
            },
        };
        let (start, end) = (anchor.min(head), anchor.max(head));
        let mut span = self.span.borrow_mut();
        if span.as_ref().is_none_or(|s| s.start != start || s.end != end) {
            *span = Some(Span {
                scope: block.scope.clone(),
                start,
                end,
                owner: block.focus.clone(),
                menu: None,
            });
            window.refresh();
        }
        true
    }

    pub(super) fn copy(&self, block: &TextSelection, cx: &App) -> Option<String> {
        let span = self.span.borrow();
        let span = span.as_ref()?;
        span.range(block)?;
        let mut parts = Vec::new();
        for entity in self.members.borrow().values().filter_map(WeakEntity::upgrade) {
            let other = if entity.entity_id() == block.id {
                block
            } else {
                entity.read(cx)
            };
            let order = other.order.get();
            // An empty paragraph inside the span represents a blank line.
            // A zero-width selection at either endpoint contributes no text.
            if let Some(range) = span.range(other)
                && (!range.is_empty() || (order != span.start.order && order != span.end.order))
            {
                parts.push((order, &other.doc.text[range]));
            }
        }
        parts.sort_unstable_by_key(|part| part.0);
        let bytes = parts.iter().map(|(_, part)| part.len()).sum::<usize>();
        let mut text = String::with_capacity(bytes + parts.len().saturating_sub(1));
        for (index, (_, part)) in parts.into_iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(part);
        }
        Some(text)
    }
}
