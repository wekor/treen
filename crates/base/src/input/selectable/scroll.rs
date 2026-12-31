//! Keep a drag moving while its pointer is held near a clipping edge.

use super::TextSelection;
use gpui::*;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct EdgeScroll {
    order: usize,
    position: Point<Pixels>,
    last_frame: Instant,
    last_top: Option<Pixels>,
    stalled: u8,
}

impl TextSelection {
    // Kit's ramp begins 16 px inside the viewport and reaches full speed
    // 80 px outside. Positive wheel deltas move the content down.
    fn edge_delta(&self, y: Pixels, cx: &App) -> Option<(Pixels, Pixels)> {
        let mask = self.placement.borrow().as_ref()?.mask();
        if mask.size.width < px(2.) || mask.size.height < px(2.) {
            return None;
        }
        let down = y > mask.center().y;
        let inside = (mask.size.height / 2.).min(px(16.));
        if (down && y <= mask.bottom() - inside) || (!down && y >= mask.top() + inside) {
            return None;
        }
        let (edge, limit) = self.blocks.scroll_edge(self, mask, down, cx)?;
        let distance = if down { y - edge } else { edge - y };
        let ramp = (distance + inside) / (px(80.) + inside);
        if ramp <= 0. {
            return None;
        }
        let speed = px(12. + 52. * ramp.min(1.));
        Some((if down { -speed } else { speed }, limit))
    }

    pub(super) fn track_edge(&self, position: Point<Pixels>, window: &Window, cx: &Context<Self>) {
        let order = self.order.get();
        if let Some(mut scroll) = self.blocks.scroll.get()
            && scroll.order == order
        {
            scroll.position = position;
            self.blocks.scroll.set(Some(scroll));
            return;
        }
        if self.edge_delta(position.y, cx).is_some() {
            self.queue_scroll(
                EdgeScroll {
                    order,
                    position,
                    last_frame: cx.background_executor().now(),
                    last_top: None,
                    stalled: 0,
                },
                window,
                cx,
            );
        }
    }

    fn queue_scroll(&self, scroll: EdgeScroll, window: &Window, cx: &Context<Self>) {
        self.blocks.scroll.set(Some(scroll));
        let anchor = cx.weak_entity();
        let order = scroll.order;
        window.on_next_frame(move |window, cx| {
            // Dispatch outside the entity update. The host's scroll listeners
            // can read selection state and invalidate their own view.
            if let Ok(Some(event)) = anchor.update(cx, |s, cx| s.scroll_frame(order, window, cx)) {
                window.dispatch_event(event.to_platform_input(), cx);
            }
        });
    }

    fn scroll_frame(&mut self, order: usize, window: &mut Window, cx: &mut Context<Self>) -> Option<ScrollEvent> {
        let mut scroll = self.blocks.scroll.get()?;
        if scroll.order != order {
            return None;
        }
        self.blocks.scroll.set(None);
        if !self.blocks.dragging_from(self) || self.order.get() != order {
            return None;
        }
        if !self.focus.is_focused(window)
            || !window.is_window_active()
            || window.has_active_prompt()
            || cx.has_active_drag()
        {
            self.blocks.end_drag();
            return None;
        }
        // The previous wheel step can put a different block under a stationary pointer.
        self.drag_to(scroll.position, window, cx);
        let (delta, limit) = self.edge_delta(scroll.position.y, cx)?;
        let placement = self.placement.borrow();
        let p = placement.as_ref()?;
        let top = p.hitbox.bounds.top();
        if scroll.last_top == Some(top) {
            scroll.stalled += 1;
            if scroll.stalled >= 3 {
                return None;
            }
        } else {
            scroll.stalled = 0;
        }
        scroll.last_top = Some(top);
        let now = cx.background_executor().now();
        let elapsed = now.saturating_duration_since(scroll.last_frame).as_secs_f32();
        let step = (delta * (elapsed / 0.016).clamp(0.25, 2.)).clamp(-limit, limit);
        scroll.last_frame = now;
        self.queue_scroll(scroll, window, cx);
        let mask = p.mask();
        Some(ScrollEvent {
            position: point(
                scroll.position.x.clamp(mask.left() + px(1.), mask.right() - px(1.)),
                scroll.position.y.clamp(mask.top() + px(1.), mask.bottom() - px(1.)),
            ),
            delta: ScrollDelta::Pixels(point(px(0.), step)),
            modifiers: window.modifiers(),
            ..Default::default()
        })
    }
}
