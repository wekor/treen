//! Controlled single-value and interval sliders.

use crate::{ActiveTheme as _, Size, field, focus_ring, tr};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{ops::RangeInclusive, rc::Rc};
use treen_base::{OnSlide, SliderInput};

const RADIUS: Pixels = px(8.);
const TRACK: Pixels = px(6.);

/// A linear slider with one or two thumbs. The minimum is at the left or bottom.
/// Arrow keys change one step, Page Up and Page Down change ten. Home and End
/// reach both limits, even when the step does not divide the range evenly.
///
/// ```
/// use treen_ui::Slider;
///
/// let zoom = Slider::new("zoom").accessibility_label("Zoom")
///     .range(0.5..=2.0).step(0.1).value(1.0)
///     .on_change(|&zoom, _, _| println!("{zoom:.1}"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Slider<const N: usize = 1> {
    id: ElementId,
    axis: Axis,
    range: RangeInclusive<f64>,
    step: f64,
    values: [f64; N],
    label: Option<SharedString>,
    disabled: bool,
    change: Option<OnSlide<[f64; N]>>,
    commit: Option<OnSlide<[f64; N]>>,
    reversed: bool,
    style: StyleRefinement,
}

impl Slider {
    /// Start at zero on a horizontal scale from 0 to 100 with unit steps.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::build(id.into(), [0.])
    }

    /// Select an interval. Both callbacks receive ordered [lower, upper] values.
    ///
    /// ```
    /// use treen_ui::Slider;
    /// let price = Slider::between("price", [20., 80.])
    ///     .accessibility_label("Price")
    ///     .on_change(|&[low, high], _, _| println!("{low} to {high}"))
    ///     .on_commit(|&limits, _, _| println!("{limits:?}"));
    /// ```
    pub fn between(id: impl Into<ElementId>, values: [f64; 2]) -> Slider<2> {
        Slider::build(id.into(), values)
    }

    /// Supply the current value. It is displayed at the nearest stop.
    pub fn value(mut self, value: f64) -> Self {
        self.values = [value];
        self
    }

    /// Receive a proposed value. Without a listener the slider is fixed.
    pub fn on_change(mut self, change: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(move |v, w, cx| change(&v[0], w, cx)));
        self
    }

    /// Receive the final value after a drag, keyboard edit or accessibility edit.
    pub fn on_commit(mut self, commit: impl Fn(&f64, &mut Window, &mut App) + 'static) -> Self {
        self.commit = Some(Rc::new(move |v, w, cx| commit(&v[0], w, cx)));
        self
    }
}

impl Slider<2> {
    /// Receive both endpoints whenever a thumb moves.
    pub fn on_change(mut self, change: impl Fn(&[f64; 2], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }

    /// Receive both endpoints after a drag, keyboard edit or accessibility edit.
    pub fn on_commit(mut self, commit: impl Fn(&[f64; 2], &mut Window, &mut App) + 'static) -> Self {
        self.commit = Some(Rc::new(commit));
        self
    }
}

impl<const N: usize> Slider<N> {
    fn build(id: ElementId, values: [f64; N]) -> Self {
        Self {
            id,
            axis: Axis::Horizontal,
            range: 0.0..=100.,
            step: 1.,
            values,
            label: None,
            disabled: false,
            change: None,
            commit: None,
            reversed: false,
            style: StyleRefinement::default(),
        }
    }

    /// Select horizontal or vertical input.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Set inclusive bounds. Empty or invalid ranges disable the slider.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    /// Set a positive finite step measured from the lower bound. Other values default to one.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Place the low end at the right (e.g. RTL layouts) or the top.
    pub fn reversed(mut self, reversed: bool) -> Self {
        self.reversed = reversed;
        self
    }

    /// Exclude this slider from pointer and keyboard interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Provide a name outside a labeled field.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl<const N: usize> Styled for Slider<N> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<const N: usize> RenderOnce for Slider<N> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut input = SliderInput::new(self.range, self.step, self.values);
        input.change = self.change.filter(|_| !self.disabled);
        input.release = self.commit;
        input.reversed = self.reversed;
        let disabled = !input.enabled();
        let options = field::control_state(false, disabled, false);
        let fractions = input.fractions();
        let (root, handles) = input.bind(self.id, self.axis, RADIUS, window, cx);
        let t = cx.theme();
        let color = if options.invalid { t.destructive } else { t.primary };
        let label = self.label.or_else(field::control_name);
        let ring = focus_ring(cx);
        let mut handles = handles.map(IntoIterator::into_iter);
        let mut track = div().relative().flex_1().rounded_full().bg(t.muted);
        let other = fractions.get(1).copied().unwrap_or(if self.reversed { 1. } else { 0. });
        let start = relative(fractions[0].min(other));
        let end = relative(1. - fractions[0].max(other));
        let fill = div().absolute().rounded_full().bg(color);
        let axis = self.axis;
        track = match axis {
            Axis::Horizontal => track.h(TRACK).mx(RADIUS).child(fill.left(start).right(end).h_full()),
            Axis::Vertical => track.w(TRACK).my(RADIUS).child(fill.bottom(start).top(end).w_full()),
        };
        for (i, f) in fractions.into_iter().enumerate() {
            let offset = TRACK / 2. - RADIUS;
            let thumb = div()
                .size(RADIUS * 2.)
                .rounded_full()
                .bg(t.background)
                .border_2()
                .border_color(color);
            let position = |s: Div| match axis {
                Axis::Horizontal => s.absolute().left(relative(f)).ml(-RADIUS).top(offset),
                Axis::Vertical => s.absolute().bottom(relative(f)).mb(-RADIUS).left(offset),
            };
            if let Some(handle) = handles.as_mut().and_then(Iterator::next) {
                let name = tr(if i == 0 { "slider.lower" } else { "slider.upper" });
                let name: SharedString = label
                    .as_ref()
                    .map_or_else(|| name.into(), |s| format!("{s} {name}").into());
                let handle = field::feedback(handle, options)
                    .size_full()
                    .rounded_full()
                    .aria_label(name);
                let shadow = ring.clone();
                track = track.child(position(thumb).child(handle.focus_visible(move |s| s.shadow(shadow))));
            } else {
                track = track.child(position(thumb));
            }
        }
        let height = Size::Medium.control_height(t);
        let root = match axis {
            Axis::Horizontal => root.w_full().h(height),
            Axis::Vertical => root.flex_col().h_full().w(height),
        };
        field::feedback(root, options)
            .relative()
            .flex()
            .items_center()
            .rounded(t.radius().md)
            .when_some(label, |s, label| s.aria_label(label))
            .when(disabled, |s| {
                s.opacity(t.tokens().disabled_opacity).cursor_not_allowed()
            })
            .when(!disabled, |s| s.cursor_pointer())
            .when(N == 1 && !disabled, |s| s.focus_visible(move |s| s.shadow(ring)))
            .map(crate::overrides(&self.style))
            .child(track)
    }
}

#[cfg(test)]
mod tests;
