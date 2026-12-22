//! Single-axis scrollbar geometry and pointer input. The owner decides visibility and paints the thumb.

use super::ScrollTarget;
use gpui::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Default)]
struct Pointer {
    hovered: bool,
    grab: Option<Pixels>,
}

/// Persistent interaction state for one scroll axis.
#[derive(Clone, Default)]
pub struct Scrollbar(Rc<Cell<Pointer>>);

/// A measured scrollbar for this frame. Bind it during paint to receive pointer input.
pub struct ScrollThumb {
    handle: ScrollTarget,
    axis: Axis,
    hitbox: Hitbox,
    pointer: Scrollbar,
    geometry: Geometry,
}

#[derive(Debug, Clone, Copy)]
struct Geometry {
    start: Pixels,
    length: Pixels,
    travel: Pixels,
    extent: Pixels,
}

impl Geometry {
    fn new(track: Pixels, viewport: Pixels, extent: Pixels, offset: Pixels, minimum: Pixels) -> Option<Self> {
        if track <= px(0.) || viewport <= px(0.) || extent <= px(0.) {
            return None;
        }
        // Even a very short track must leave room to reach the end by dragging.
        let length = (track * (viewport / (viewport + extent))).max(minimum.min(track * 0.5));
        let travel = track - length;
        // At very large scales a subpixel extent may round away entirely.
        if travel <= px(0.) {
            return None;
        }
        let start = travel * (-offset / extent).clamp(0., 1.);
        Some(Self {
            start,
            length,
            travel,
            extent,
        })
    }

    fn offset(self, position: Pixels) -> Pixels {
        -self.extent * (position / self.travel).clamp(0., 1.)
    }
}

impl Scrollbar {
    /// Whether the pointer is over the track or currently dragging the thumb.
    pub fn active(&self) -> bool {
        let pointer = self.0.get();
        pointer.hovered || pointer.grab.is_some()
    }

    /// Whether the user is holding this thumb.
    pub fn dragging(&self) -> bool {
        self.0.get().grab.is_some()
    }

    /// Measure the thumb after the scrolled content was laid out. An empty track takes no input.
    pub fn prepaint(
        &self,
        axis: Axis,
        handle: &ScrollTarget,
        track: Bounds<Pixels>,
        minimum: Pixels,
        window: &mut Window,
    ) -> Option<ScrollThumb> {
        let geometry = Geometry::new(
            track.size.along(axis),
            handle.bounds().size.along(axis),
            handle.max_offset().along(axis),
            handle.offset().along(axis),
            minimum,
        )?;
        Some(ScrollThumb {
            handle: handle.clone(),
            axis,
            hitbox: window.insert_hitbox(track, HitboxBehavior::BlockMouseExceptScroll),
            pointer: self.clone(),
            geometry,
        })
    }
}

impl ScrollThumb {
    /// The thumb's full hit area. A visual inset can be applied independently.
    pub fn bounds(&self) -> Bounds<Pixels> {
        let track = self.hitbox.bounds;
        Bounds::new(
            track.origin.apply_along(self.axis, |p| p + self.geometry.start),
            track.size.apply_along(self.axis, |_| self.geometry.length),
        )
    }

    /// Register track jumps and thumb dragging, retaining the grab position outside the track.
    pub fn bind(self, window: &mut Window) {
        let Self {
            handle,
            axis,
            hitbox,
            pointer,
            geometry,
        } = self;
        let view = window.current_view();
        let origin = hitbox.bounds.origin.along(axis);
        let scroll = move |handle: &ScrollTarget, position| {
            let offset = handle.offset();
            let next = offset.apply_along(axis, |_| geometry.offset(position));
            if offset != next {
                handle.set_offset(next);
            }
        };
        let down = pointer.0.clone();
        let track = handle.clone();
        let id = hitbox.id;
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if !phase.bubble() || event.button != MouseButton::Left || !id.is_hovered(window) {
                return;
            }
            track.set_dragging(true);
            let position = event.position.along(axis) - origin;
            let within = position - geometry.start;
            let grab = if (px(0.)..=geometry.length).contains(&within) {
                within
            } else {
                let half = geometry.length / 2.;
                scroll(&track, position - half);
                half
            };
            down.set(Pointer {
                hovered: true,
                grab: Some(grab),
            });
            window.prevent_default();
            cx.stop_propagation();
            cx.notify(view);
        });

        let moving = pointer.0.clone();
        let drag = handle.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            let mut state = moving.get();
            if let Some(grab) = state.grab
                && event.dragging()
            {
                scroll(&drag, event.position.along(axis) - origin - grab);
                cx.stop_propagation();
            } else {
                let hovered = id.is_hovered(window);
                if state.hovered == hovered && state.grab.is_none() {
                    return;
                }
                if state.grab.is_some() {
                    drag.set_dragging(false);
                }
                state = Pointer { hovered, grab: None };
            }
            moving.set(state);
            cx.notify(view);
        });

        // A window exit can arrive without a final move. A drag still owns its grab until release.
        let exiting = pointer.0.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase.capture() && exiting.get().hovered {
                exiting.set(Pointer {
                    hovered: false,
                    ..exiting.get()
                });
                cx.notify(view);
            }
        });

        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase.capture() && event.button == MouseButton::Left && pointer.dragging() {
                handle.set_dragging(false);
                pointer.0.set(Pointer {
                    hovered: id.is_hovered(window),
                    grab: None,
                });
                cx.stop_propagation();
                cx.notify(view);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Geometry;
    use gpui::px;

    #[test]
    fn offset_and_thumb_position_are_inverse_even_on_a_short_track() {
        for track in [12., 120., 600.] {
            for offset in [0., -100., -4_999_800.] {
                let g = Geometry::new(px(track), px(200.), px(4_999_800.), px(offset), px(48.)).unwrap();
                assert!((g.offset(g.start) - px(offset)).abs() < px(0.5));
                assert_eq!(g.offset(px(-2.)), px(0.));
                assert_eq!(g.offset(px(track)), px(-4_999_800.));
            }
        }
        assert!(Geometry::new(px(88.), px(88.), px(0.), px(0.), px(48.)).is_none());
        assert!(Geometry::new(px(88.), px(88.), px(f32::EPSILON), px(0.), px(48.)).is_none());
    }
}
