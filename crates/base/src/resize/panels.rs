//! Relative pane sizes allow hiding a pane without losing its share.

use super::{OnResize, resize_handle, splitter::length};
use gpui::*;
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

/// A new set of weights in declaration order, including fixed and hidden panes.
pub type OnPanelResize = Rc<dyn Fn(&[f32], &mut Window, &mut App)>;

/// A flexible pane grows in proportion to its weight, subject to pixel limits.
pub struct PanelSize {
    weight: f32,
    min: Pixels,
    max: Pixels,
    visible: bool,
    actual: Cell<Pixels>,
}

impl PanelSize {
    /// Equal limits make a fixed pane. Hidden panes take no space.
    pub fn new(weight: f32, limits: RangeInclusive<Pixels>, visible: bool) -> Self {
        let min = length(*limits.start());
        let max = length(*limits.end()).max(min);
        let weight = if weight.is_finite() && weight >= 0. { weight } else { 1. };
        Self {
            weight,
            min,
            max,
            visible,
            actual: Cell::default(),
        }
    }

    fn flexible(&self) -> bool {
        self.visible && self.min < self.max
    }

    fn size(&self) -> Pixels {
        self.actual.get()
    }

    fn capacity(&self, grow: bool) -> Pixels {
        if !self.flexible() {
            return px(0.);
        }
        if grow {
            self.max - self.size()
        } else {
            self.size() - self.min
        }
    }
}

/// One layout snapshot shared by the group's dividers.
#[derive(Clone)]
pub struct PanelGroup {
    panes: Rc<[PanelSize]>,
    axis: Axis,
    total: f32,
    unit: f32,
}

impl PanelGroup {
    /// Use the same order for declarations, rendering and callbacks.
    pub fn new(axis: Axis, panes: impl IntoIterator<Item = PanelSize>) -> Self {
        let panes: Rc<[_]> = panes.into_iter().collect();
        let total = panes.iter().filter(|p| p.flexible()).map(|p| p.weight).sum();
        let unit = panes
            .iter()
            .filter(|p| p.flexible() && p.weight > 0.)
            .map(|p| p.weight)
            .reduce(f32::min)
            .unwrap_or(1.);
        Self {
            panes,
            axis,
            total,
            unit,
        }
    }

    /// Build the flex child at this index. Add clipped content and then the divider.
    pub fn pane(&self, index: usize) -> Div {
        let p = &self.panes[index];
        let axis = self.axis;
        let panes = self.panes.clone();
        let measure = canvas(
            move |bounds, _, _| panes[index].actual.set(bounds.size.along(axis)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let pane = div().relative().min_w_0().min_h_0().child(measure);
        let pane = if p.flexible() {
            let grow = if self.total > 0. { p.weight / self.unit } else { 1. };
            // GPUI treats a sum below one as a request to leave free space.
            pane.flex_basis(px(0.)).flex_grow(grow)
        } else {
            pane.flex_none().flex_basis(p.min)
        };
        match axis {
            Axis::Horizontal => pane.min_w(p.min).max_w(p.max),
            Axis::Vertical => pane.min_h(p.min).max_h(p.max),
        }
    }

    fn bounds(&self, index: usize) -> (Pixels, RangeInclusive<Pixels>) {
        let (left, right) = self.panes.split_at(index);
        let position = left.iter().map(PanelSize::size).sum::<Pixels>();
        let capacity = |panes: &[PanelSize], grow| panes.iter().map(|p| p.capacity(grow)).sum::<Pixels>();
        let back = capacity(left, false).min(capacity(right, true));
        let forward = capacity(left, true).min(capacity(right, false));
        (position, (position - back)..=(position + forward))
    }

    fn resize(&self, index: usize, position: Pixels) -> Vec<f32> {
        // The handle already clamped the position to the group's limits.
        let current = self.panes[..index].iter().map(PanelSize::size).sum::<Pixels>();
        let total = self
            .panes
            .iter()
            .filter(|p| p.flexible())
            .map(PanelSize::size)
            .sum::<Pixels>();
        let mut weights: Vec<_> = self.panes.iter().map(|p| p.weight).collect();
        if total == px(0.) {
            return weights;
        }
        let weight = if self.total > 0. { self.total } else { 1. };
        // Exhaust each neighbor before moving the next flexible pane. Convert
        // measured sizes back to shares without changing hidden or fixed entries.
        let mut shift = |i: usize, amount: &mut Pixels| {
            let p = &self.panes[i];
            if p.flexible() {
                let next = (p.size() + *amount).clamp(p.min, p.max);
                *amount -= next - p.size();
                weights[i] = weight * (next / total);
            }
        };
        let mut left = position - current;
        for i in (0..index).rev() {
            shift(i, &mut left);
        }
        let mut right = current - position;
        for i in index..self.panes.len() {
            shift(i, &mut right);
        }
        weights
    }

    /// Check whether either side can exchange space with the other.
    pub fn adjustable(&self, index: usize) -> bool {
        let (left, right) = self.panes.split_at(index);
        left.iter().rev().any(PanelSize::flexible) && right.iter().any(PanelSize::flexible)
    }

    /// Place this divider on the leading edge of the named pane.
    pub fn divider(
        &self,
        index: usize,
        id: ElementId,
        change: Option<OnPanelResize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let group = self.clone();
        let edit = change.filter(|_| self.adjustable(index)).map(|change| {
            let group = group.clone();
            Rc::new(move |&next: &Pixels, w: &mut Window, cx: &mut App| change(&group.resize(index, next), w, cx))
                as OnResize
        });
        resize_handle(id, self.axis, move || group.bounds(index), edit, window, cx)
    }
}
