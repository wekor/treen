//! Mouse gestures over one or more read-only text blocks.

use super::{Blocks, Selection, TextSelection};
use gpui::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Character,
    Word,
    Line,
}

// Preserve both edges of the original unit when the drag reverses direction.
#[derive(Clone, Copy)]
pub(super) struct Anchor {
    pub(super) id: EntityId,
    pub(super) unit: Unit,
    pub(super) initial: Selection,
}

impl TextSelection {
    pub(super) fn hit(&self, position: Point<Pixels>, unit: Unit) -> Option<Selection> {
        let placement = self.placement.borrow();
        let p = placement.as_ref()?;
        let index = p.index_at(position, &self.doc.text, unit == Unit::Character);
        // Keep a double click in its original word on release without
        // running the segmenter again. Wrapping may have changed meanwhile.
        if unit != Unit::Character
            && let Some(anchor) = self.blocks.anchor.get()
            && anchor.id == self.id
            && anchor.unit == unit
            && anchor.initial.range().contains(&index)
        {
            return Some(anchor.initial);
        }
        Some(match unit {
            Unit::Character => Selection::at(index),
            Unit::Word => {
                let text = &self.doc.text;
                let index = if index == text.len() && !text.ends_with('\n') {
                    text.floor_char_boundary(index.saturating_sub(1))
                } else {
                    index
                };
                self.doc.word_at(index)
            }
            Unit::Line => self.doc.line_at(index),
        })
    }

    fn press(&mut self, event: &MouseDownEvent, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.truncated {
            self.select(Selection::default(), cx);
            return;
        }
        if extend {
            self.drag_to(event.position, window, cx);
        } else {
            let unit = match event.click_count {
                2 => Unit::Word,
                3.. => Unit::Line,
                _ => Unit::Character,
            };
            let Some(initial) = self.hit(event.position, unit) else {
                return;
            };
            self.blocks.anchor.set(Some(Anchor {
                id: self.id,
                unit,
                initial,
            }));
            self.select(initial, cx);
        }
        self.blocks.dragging.set(true);
    }

    pub(super) fn drag_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(anchor) = self.blocks.anchor.get() else { return };
        let initial = anchor.initial;
        if self.blocks.extend(self, anchor, position, window, cx) {
            self.select(Selection::at(initial.anchor), cx);
        } else if let Some(hit) = self.hit(position, anchor.unit) {
            let selection = if hit.anchor < initial.anchor {
                Selection {
                    anchor: initial.head,
                    head: hit.anchor,
                }
            } else {
                Selection {
                    anchor: initial.anchor,
                    head: hit.head.max(initial.head),
                }
            };
            self.select(selection, cx);
        }
    }

    fn update_drag(position: Point<Pixels>, release: bool, window: &mut Window, cx: &mut App) {
        let Some(state) = Blocks::dragged(window, cx) else {
            return;
        };
        state.update(cx, |s, cx| {
            if !s.focus.is_focused(window) || window.has_active_prompt() || cx.has_active_drag() {
                s.blocks.end_drag();
                return;
            }
            s.drag_to(position, window, cx);
            if release {
                s.blocks.end_drag();
            } else {
                s.track_edge(position, window, cx);
            }
            cx.stop_propagation();
        });
    }

    pub(super) fn bind_pointer(state: &Entity<Self>, blocks: &Blocks, window: &mut Window) {
        // Use a single listener for both phases. An outside press must clear
        // the old selection even if the new target consumes the event.
        let press = state.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let current = press.read(cx);
            let Some((target, bounds)) = current
                .placement
                .borrow()
                .as_ref()
                .map(|p| (p.hitbox.id, p.hitbox.bounds))
            else {
                return;
            };
            if window.has_active_prompt() {
                return;
            }
            let extend = event.button == MouseButton::Left && event.click_count == 1 && event.modifiers.shift;
            if phase.capture() {
                if event.button == MouseButton::Left {
                    current.blocks.capture(current, extend, window);
                }
                if current.focus.is_focused(window)
                    && !bounds.contains(&event.position)
                    && !current.blocks.hovered(window, cx)
                {
                    current.blocks.clear(window);
                    press.update(cx, |s, cx| {
                        if !extend {
                            s.blocks.forget(s);
                        }
                        s.select(Selection::default(), cx);
                    });
                }
            } else if event.button == MouseButton::Right && target.is_hovered(window) {
                if let Some(callback) = current.secondary_click.get() {
                    callback(&press, event.position, window, cx);
                }
            } else if event.button == MouseButton::Left && target.is_hovered(window) {
                let anchor = if extend {
                    current.blocks.extension(current, window, cx)
                } else {
                    None
                };
                anchor
                    .as_ref()
                    .unwrap_or(&press)
                    .update(cx, |s, cx| s.press(event, anchor.is_some(), window, cx));
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        // Adjacent labels share the drag listeners. Keep a set in each view
        // because GPUI can replay a cached view without painting its siblings.
        let view = window.current_view();
        if blocks.listener_view.replace(Some(view)) == Some(view) {
            return;
        }
        window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
            if phase.capture() {
                if event.dragging() {
                    TextSelection::update_drag(event.position, false, window, cx);
                } else {
                    Blocks::cancel_drag(window, cx);
                }
            }
        });
        window.on_mouse_event(|_: &MouseExitEvent, phase, window, cx| {
            if phase.capture() {
                Blocks::cancel_drag(window, cx);
            }
        });
        window.on_mouse_event(|event: &MouseUpEvent, phase, window, cx| {
            if phase.capture() && event.button == MouseButton::Left {
                TextSelection::update_drag(event.position, true, window, cx);
            }
        });
    }
}
