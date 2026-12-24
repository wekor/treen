//! Normalized, linear slider input shared by the pointer, keyboard and assistive technology.

mod scale;
#[cfg(test)]
mod tests;

pub use scale::SliderScale;

use crate::interaction::{axis_drag, block_primary_press, stored_focus};
use gpui::*;
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

/// Called with a proposed value, already snapped to the slider's scale.
pub type OnSlide<T = f64> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

impl SliderScale {
    fn key(self, key: &str, axis: Axis, reversed: bool) -> Option<f64> {
        // Reverse only the arrows along the track. Page keys still change the numeric value.
        let direction = |along| if reversed && axis == along { -1 } else { 1 };
        Some(match key {
            "left" => self.advance(-direction(Axis::Horizontal)),
            "right" => self.advance(direction(Axis::Horizontal)),
            "down" => self.advance(-direction(Axis::Vertical)),
            "up" => self.advance(direction(Axis::Vertical)),
            "pageup" => self.advance(10),
            "pagedown" => self.advance(-10),
            "home" => self.min,
            "end" => self.max,
            _ => return None,
        })
    }

    /// Bind a single slider. Use SliderInput to also listen for release.
    pub fn control(
        self,
        id: ElementId,
        axis: Axis,
        radius: Pixels,
        change: Option<OnSlide>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let mut input = SliderInput::new(self.min..=self.max, self.step, [self.value]);
        if let Some(change) = change {
            input.change = Some(Rc::new(move |&[v], w, cx| change(&v, w, cx)));
        }
        input.bind(id, axis, radius, window, cx).0
    }
}

/// A controlled slider. Each thumb stays on the same scale and cannot cross its neighbor.
pub struct SliderInput<const N: usize> {
    scale: SliderScale,
    values: Cell<[f64; N]>,
    /// Put the minimum at the right or top.
    pub reversed: bool,
    /// Continuous updates. No listener disables the control.
    pub change: Option<OnSlide<[f64; N]>>,
    /// Final value on pointer release or a successful keyboard or accessibility edit.
    pub release: Option<OnSlide<[f64; N]>>,
}

#[derive(Clone, Copy)]
struct Track {
    start: Pixels,
    length: Pixels,
    radius: Pixels,
}

#[derive(Clone, Copy)]
struct ThumbDrag {
    index: Option<usize>,
    offset: Pixels,
}

impl Track {
    fn value(self, at: Pixels, scale: SliderScale) -> f64 {
        let fraction = ((at - self.start) / self.length).clamp(0., 1.);
        scale.snap(scale.min + (scale.max - scale.min) * f64::from(fraction))
    }

    fn new(axis: Axis, bounds: Bounds<Pixels>, radius: Pixels, reversed: bool) -> Self {
        let start = bounds.origin.along(axis) + radius;
        let length = (bounds.size.along(axis) - radius * 2.).max(px(0.));
        if (axis == Axis::Vertical) != reversed {
            Self {
                start: start + length,
                length: -length,
                radius,
            }
        } else {
            Self { start, length, radius }
        }
    }
}

impl<const N: usize> SliderInput<N> {
    /// Accept one value or two inclusive endpoints. Reversed endpoints are sorted.
    pub fn new(range: RangeInclusive<f64>, step: f64, values: [f64; N]) -> Self {
        const { assert!(N == 1 || N == 2) };
        let scale = SliderScale::new(range, step, values[0]);
        let mut values = values.map(|v| scale.snap(v));
        if N == 2 && values[0] > values[1] {
            values.swap(0, 1);
        }
        Self {
            scale,
            values: Cell::new(values),
            reversed: false,
            change: None,
            release: None,
        }
    }

    /// Whether the control accepts input.
    pub fn enabled(&self) -> bool {
        self.change.is_some() && self.scale.adjustable()
    }

    /// Visual fractions measured from the left or bottom of the track.
    pub fn fractions(&self) -> [f32; N] {
        self.values.get().map(|value| {
            let fraction = SliderScale { value, ..self.scale }.fraction();
            if self.reversed { 1. - fraction } else { fraction }
        })
    }

    fn limits(&self, index: usize) -> (f64, f64) {
        let v = self.values.get();
        let min = if index == 0 { self.scale.min } else { v[index - 1] };
        let max = v.get(index + 1).copied().unwrap_or(self.scale.max);
        (min, max)
    }

    fn update(&self, index: usize, value: f64, w: &mut Window, cx: &mut App) -> bool {
        let Some(change) = &self.change else { return false };
        let (min, max) = self.limits(index);
        let value = value.clamp(min, max);
        let mut values = self.values.get();
        if value == values[index] || !value.is_finite() {
            return false;
        }
        values[index] = value;
        self.values.set(values);
        change(&values, w, cx);
        true
    }

    fn finish(&self, w: &mut Window, cx: &mut App) {
        if let Some(release) = &self.release {
            release(&self.values.get(), w, cx);
        }
    }

    fn begin_drag(
        &self,
        track: Track,
        at: Pixels,
        focus: &[FocusHandle; N],
        w: &mut Window,
        cx: &mut App,
    ) -> ThumbDrag {
        let values = self.values.get();
        let offsets = values.map(|value| {
            let f = SliderScale { value, ..self.scale }.fraction();
            at - (track.start + track.length * f)
        });
        let coincident = N == 2 && values[0] == values[1];
        let i = if coincident {
            let toward_max = (offsets[0] > px(0.)) == (track.length > px(0.));
            usize::from(if offsets[0] == px(0.) {
                values[0] == self.scale.min
            } else {
                toward_max
            })
        } else {
            usize::from(N == 2 && offsets[1].abs() < offsets[0].abs())
        };
        w.focus(&focus[i], cx);
        if offsets[i].abs() <= track.radius {
            // When both thumbs coincide, the first movement selects a thumb.
            // Reversing course must not switch it mid-drag.
            return ThumbDrag {
                index: (!coincident).then_some(i),
                offset: offsets[i],
            };
        }
        if track.length != px(0.) {
            self.update(i, track.value(at, self.scale), w, cx);
        }
        ThumbDrag {
            index: Some(i),
            offset: px(0.),
        }
    }

    fn thumb(
        self: &Rc<Self>,
        root: Stateful<Div>,
        index: usize,
        axis: Axis,
        focus: Option<&FocusHandle>,
    ) -> Stateful<Div> {
        let (min, max) = self.limits(index);
        let scale = SliderScale {
            value: self.values.get()[index],
            ..self.scale
        };
        let mut root = root
            .role(Role::Slider)
            .aria_orientation(if axis == Axis::Horizontal {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            })
            .aria_min_numeric_value(min)
            .aria_max_numeric_value(max)
            .aria_numeric_value(scale.value)
            .aria_numeric_value_step(scale.step);
        let Some(focus) = focus else {
            return root.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
        };
        let input = self.clone();
        let edit = move |value, w: &mut Window, cx: &mut App| {
            if input.update(index, value, w, cx) {
                input.finish(w, cx);
            }
        };
        for (action, steps) in [(AccessibleAction::Increment, 1), (AccessibleAction::Decrement, -1)] {
            let edit = edit.clone();
            root = root.on_a11y_action(action, move |_, w, cx| edit(scale.advance(steps), w, cx));
        }
        let set = edit.clone();
        let reversed = self.reversed;
        root.track_focus(focus)
            .on_a11y_action(AccessibleAction::SetValue, move |data, w, cx| {
                if let Some(accesskit::ActionData::NumericValue(value)) = data
                    && value.is_finite()
                {
                    set(scale.snap(*value), w, cx);
                }
            })
            .on_key_down(move |event, w, cx| {
                if event.keystroke.modifiers.modified() || w.default_prevented() {
                    return;
                }
                if let Some(next) = scale.key(event.keystroke.key.as_str(), axis, reversed) {
                    edit(next, w, cx);
                    w.prevent_default();
                    cx.stop_propagation();
                }
            })
    }

    /// For a single thumb the root is the slider. For two thumbs, position the
    /// returned focusable elements on the track in ascending value order.
    pub fn bind(
        self,
        id: ElementId,
        axis: Axis,
        radius: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Option<[Stateful<Div>; N]>) {
        let input = Rc::new(self);
        let thumb_id = |i: usize| {
            if N == 1 {
                id.clone()
            } else {
                (id.clone(), if i == 0 { "lower" } else { "upper" }).into()
            }
        };
        let focus: Option<[_; N]> = input
            .enabled()
            .then(|| std::array::from_fn(|i| stored_focus(&thumb_id(i), window, cx).tab_stop(true)));
        let bind = |root, i| input.thumb(root, i, axis, focus.as_ref().map(|handles| &handles[i]));
        let root = div().id(id.clone());
        let (root, thumbs) = if N == 1 {
            (bind(root, 0), None)
        } else {
            (
                root.role(Role::Group),
                Some(std::array::from_fn(|i| bind(div().id(thumb_id(i)), i))),
            )
        };
        let Some(focus) = focus else {
            return (root.on_mouse_down(MouseButton::Left, block_primary_press), thumbs);
        };
        crate::field::register_focus(&focus[0]);
        let reversed = input.reversed;
        let geometry = move |bounds| Track::new(axis, bounds, radius, reversed);
        let pressed = input.clone();
        let moving = input.clone();
        let handles = focus.clone();
        let root = axis_drag(
            root,
            axis,
            window,
            move |at, bounds, w, cx| pressed.begin_drag(geometry(bounds), at, &focus, w, cx),
            move |drag, at, bounds, w, cx| {
                let track = geometry(bounds);
                if track.length == px(0.) {
                    return;
                }
                let value = track.value(at - drag.offset, moving.scale);
                if drag.index.is_none() && value == moving.values.get()[0] {
                    return;
                }
                let index = drag.index.get_or_insert_with(|| {
                    let i = usize::from(value > moving.values.get()[0]);
                    w.focus(&handles[i], cx);
                    i
                });
                moving.update(*index, value, w, cx);
            },
            move |w, cx| input.finish(w, cx),
        );
        (root, thumbs)
    }
}
