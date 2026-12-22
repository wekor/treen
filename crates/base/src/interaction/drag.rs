//! Mouse and touch ownership for splitters and sliders.

use gpui::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
struct Grab<T> {
    axis: Axis,
    touch: Option<Point<Pixels>>,
    last: Pixels,
    data: T,
}

// Keep only the grab offset and target across frames. Always dispatch to the
// current frame's listeners, so removing or disabling the control cancels a drag.
pub(crate) fn axis_drag<T: Copy + 'static>(
    root: Stateful<Div>,
    axis: Axis,
    window: &mut Window,
    start: impl Fn(Pixels, Bounds<Pixels>, &mut Window, &mut App) -> T + Clone + 'static,
    update: impl Fn(&mut T, Pixels, Bounds<Pixels>, &mut Window, &mut App) + Clone + 'static,
    end: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> Stateful<Div> {
    let id = Element::id(&root).expect("a stateful drag target needs an ID");
    let grab = window.with_global_id(id, |id, w| {
        w.with_element_state(id, |last: Option<Rc<Cell<Option<Grab<T>>>>>, _| {
            let grab = last.unwrap_or_default();
            (grab.clone(), grab)
        })
    });
    let surface = canvas(
        |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, w, _| {
            let begin = {
                let grab = grab.clone();
                move |position: Point<Pixels>, touch, w: &mut Window, cx: &mut App| {
                    if hitbox.id.is_hovered(w) && !w.default_prevented() {
                        let last = position.along(axis);
                        let data = start(last, bounds, w, cx);
                        grab.set(Some(Grab {
                            axis,
                            touch,
                            last,
                            data,
                        }));
                        w.prevent_default();
                        cx.stop_propagation();
                    }
                }
            };
            let press = begin.clone();
            w.on_mouse_event(move |event: &MouseDownEvent, phase, w, cx| {
                // Claim the press before a focusable thumb consumes its default action.
                if phase.capture() && event.button == MouseButton::Left {
                    press(event.position, None, w, cx);
                }
            });
            // A terminal event can contain the last movement. Do not replay a
            // position already reported to the host on the preceding frame.
            let advance = move |mut active: Grab<T>, at, w: &mut Window, cx: &mut App| {
                if active.last != at {
                    update(&mut active.data, at, bounds, w, cx);
                    active.last = at;
                }
                active
            };
            let moving = grab.clone();
            let drag = advance.clone();
            w.on_mouse_event(move |event: &MouseMoveEvent, phase, w, cx| {
                if phase.capture()
                    && let Some(active) = moving.get()
                    && active.touch.is_none()
                {
                    if active.axis == axis && event.dragging() {
                        moving.set(Some(drag(active, event.position.along(axis), w, cx)));
                        cx.stop_propagation();
                    } else {
                        moving.set(None);
                    }
                }
            });
            let leaving = grab.clone();
            w.on_mouse_event(move |_: &MouseExitEvent, phase, _, _| {
                if phase.capture() && leaving.get().is_some_and(|g| g.touch.is_none()) {
                    leaving.set(None);
                }
            });
            let released = grab.clone();
            let finish = end.clone();
            let last_move = advance.clone();
            w.on_mouse_event(move |event: &MouseUpEvent, phase, w, cx| {
                if phase.capture()
                    && event.button == MouseButton::Left
                    && let Some(active) = released.get()
                    && active.touch.is_none()
                    && active.axis == axis
                {
                    released.set(None);
                    last_move(active, event.position.along(axis), w, cx);
                    finish(w, cx);
                    cx.stop_propagation();
                }
            });
            w.on_mouse_event(move |event: &TouchDragEvent, phase, w, cx| {
                if !phase.bubble() {
                    return;
                }
                if event.phase == TouchPhase::Started {
                    begin(event.start_position, Some(event.start_position), w, cx);
                }
                let Some(active) = grab.get() else { return };
                if active.touch != Some(event.start_position) || active.axis != axis {
                    return;
                }
                cx.stop_propagation();
                match event.phase {
                    TouchPhase::Started | TouchPhase::Moved => {
                        grab.set(Some(advance(active, event.position.along(axis), w, cx)));
                    }
                    TouchPhase::Ended => {
                        grab.set(None);
                        advance(active, event.position.along(axis), w, cx);
                        end(w, cx);
                    }
                    TouchPhase::Cancelled => grab.set(None),
                }
            });
        },
    );
    root.child(surface.absolute().inset_0())
}
