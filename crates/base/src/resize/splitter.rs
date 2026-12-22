//! A controlled divider. The second pane keeps its minimum space when the container shrinks.

use crate::{
    Step,
    interaction::{ArrowKeys, axis_drag, stored_focus},
};
use gpui::*;
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

/// Called with the proposed size of the first pane.
pub type OnResize = Rc<dyn Fn(&Pixels, &mut Window, &mut App)>;

/// Single-axis constraints for two adjacent panes.
pub struct Splitter {
    axis: Axis,
    preferred: Pixels,
    min: Pixels,
    max: Pixels,
    reserve: Pixels,
    extent: Rc<Cell<Pixels>>,
}

pub(super) fn length(value: Pixels) -> Pixels {
    if f32::from(value).is_finite() {
        value.max(px(0.))
    } else {
        px(0.)
    }
}

impl Splitter {
    /// A reversed range locks the first pane to its minimum.
    pub fn new(axis: Axis, preferred: Pixels, limits: RangeInclusive<Pixels>, reserve: Pixels) -> Self {
        let min = length(*limits.start());
        let max = length(*limits.end()).max(min);
        Self {
            axis,
            preferred: length(preferred).clamp(min, max),
            min,
            max,
            reserve: length(reserve),
            extent: Rc::default(),
        }
    }

    /// Lock this split at a point between its collapsed and preferred sizes.
    /// Phases outside 0..=1 stop at the corresponding endpoint.
    pub fn collapsed(mut self, size: Pixels, expansion: impl Into<AnimationPhase>) -> Self {
        self.preferred = expansion.into().interpolate_clamped(length(size), self.preferred);
        self.min = self.preferred;
        self.max = self.preferred;
        self
    }

    fn limits(&self) -> (Pixels, Pixels) {
        let end = self.max.min((self.extent.get() - self.reserve).max(px(0.)));
        (self.min.min(end), end)
    }

    fn position(&self) -> Pixels {
        self.preferred.min(self.limits().1)
    }

    /// Lay out the panes in one pass. Only the first pane shrinks and only the second grows.
    /// Add the handle at the leading edge of the second pane, outside any clipped content.
    pub fn panes(&self) -> (Div, Div, Div) {
        let axis = self.axis;
        let extent = self.extent.clone();
        let measure = canvas(move |bounds, _, _| extent.set(bounds.size.along(axis)), |_, _, _, _| {})
            .absolute()
            .inset_0();
        let root = div().relative().flex().child(measure);
        let first = div().min_w_0().min_h_0().flex_shrink_1().overflow_hidden();
        let second = div().relative().min_w_0().min_h_0().flex_grow_1().flex_shrink_0();
        match axis {
            Axis::Horizontal => (root, first.w(self.preferred), second.w(self.reserve).max_w_full()),
            Axis::Vertical => (
                root.flex_col(),
                first.h(self.preferred),
                second.h(self.reserve).max_h_full(),
            ),
        }
    }

    /// Build a separator with pointer, arrow key and assistive input. No listener means a fixed split.
    pub fn handle(self, id: ElementId, change: Option<OnResize>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        resize_handle(
            id,
            self.axis,
            move || {
                let (lo, hi) = self.limits();
                (self.position(), lo..=hi)
            },
            change,
            window,
            cx,
        )
    }
}

/// A standalone divider for a custom layout. Read the current position and
/// limits after layout so mouse, keyboard and accessible actions agree.
pub fn resize_handle(
    id: ElementId,
    axis: Axis,
    measure: impl Fn() -> (Pixels, RangeInclusive<Pixels>) + 'static,
    change: Option<OnResize>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    const STEP: Pixels = px(8.);
    let split = Rc::new(move || {
        let (position, limits) = measure();
        let min = length(*limits.start());
        let max = length(*limits.end()).max(min);
        (min, length(position).clamp(min, max), max)
    });
    let info = split.clone();
    let disabled = change.is_none();
    let mut root = div()
        .id(id.clone())
        .role(Role::Splitter)
        .aria_orientation(match axis {
            Axis::Horizontal => Orientation::Vertical,
            Axis::Vertical => Orientation::Horizontal,
        })
        .a11y_synthetic_children(move |tree| {
            let node = tree.parent_node();
            let (min, current, max) = info();
            node.set_min_numeric_value(f32::from(min) as f64);
            node.set_max_numeric_value(f32::from(max) as f64);
            node.set_numeric_value(f32::from(current) as f64);
            node.set_numeric_value_step(f32::from(STEP) as f64);
            if disabled {
                node.set_disabled();
            }
        });
    let Some(change) = change else { return root };
    let focus = stored_focus(&id, window, cx).tab_stop(true);
    let pressed = focus.clone();
    let down = split.clone();
    let moving = split.clone();
    let drag = change.clone();
    // Several moves can arrive before layout reflects the last request.
    let last = Cell::new(None);
    root = axis_drag(
        root,
        axis,
        window,
        move |at, _, w, cx| {
            w.focus(&pressed, cx);
            at - down().1
        },
        move |offset, at, _, w, cx| {
            let (min, current, max) = moving();
            let next = (at - *offset).clamp(min, max);
            let previous = last.replace(Some(next)).unwrap_or(current);
            if next != previous {
                drag(&next, w, cx);
            }
        },
        |_, _| {},
    );
    let resize = move |step, w: &mut Window, cx: &mut App| {
        let (min, current, max) = split();
        let next = match step {
            Step::Previous => current - STEP,
            Step::Next => current + STEP,
            Step::First => min,
            Step::Last => max,
        }
        .clamp(min, max);
        if next != current {
            change(&next, w, cx);
        }
    };
    for (action, step) in [
        (AccessibleAction::Increment, Step::Next),
        (AccessibleAction::Decrement, Step::Previous),
    ] {
        let resize = resize.clone();
        root = root.on_a11y_action(action, move |_, w, cx| resize(step, w, cx));
    }
    root.track_focus(&focus).on_key_down(move |event, w, cx| {
        let keys = match axis {
            Axis::Horizontal => ArrowKeys::Horizontal,
            Axis::Vertical => ArrowKeys::Vertical,
        };
        if let Some(step) = keys.step(event, w) {
            resize(step, w, cx);
            w.prevent_default();
            cx.stop_propagation();
        }
    })
}
