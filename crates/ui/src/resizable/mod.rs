//! Two resizable panes with a controlled first pane and a flexible second pane.

use crate::{ActiveTheme as _, tr};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{ops::RangeInclusive, rc::Rc};
use treen_base::{OnResize, Splitter, Transition};

/// A split that fills its parent. Nest another split in either pane for more panels.
///
/// The host stores the preferred width (or height). A smaller window can temporarily
/// constrain the first pane without overwriting that preference. Use arrow keys,
/// Home and End on the divider or drag it with the pointer.
///
/// ```
/// use gpui::{div, px};
/// use treen_ui::Resizable;
///
/// let split = Resizable::new("workspace", div(), div())
///     .position(px(240.))
///     .limits(px(160.)..=px(400.))
///     .min_secondary(px(320.))
///     .on_resize(|&width, _, _| println!("{width:?}"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Resizable {
    id: ElementId,
    first: AnyElement,
    second: AnyElement,
    axis: Axis,
    position: Pixels,
    limits: RangeInclusive<Pixels>,
    reserve: Pixels,
    collapse: Option<(bool, Pixels)>,
    label: Option<SharedString>,
    change: Option<OnResize>,
    style: StyleRefinement,
}

impl Resizable {
    /// Create a horizontal split. Without an `on_resize` listener the divider is fixed.
    pub fn new(id: impl Into<ElementId>, first: impl IntoElement, second: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            first: first.into_any_element(),
            second: second.into_any_element(),
            axis: Axis::Horizontal,
            position: px(240.),
            limits: px(0.)..=Pixels::MAX,
            reserve: px(0.),
            collapse: None,
            label: None,
            change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Stack panes vertically or place them side by side.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Set the preferred size of the first pane in logical pixels.
    pub fn position(mut self, size: Pixels) -> Self {
        self.position = size;
        self
    }

    /// Constrain the first pane. Its minimum yields to the second pane on small windows.
    pub fn limits(mut self, limits: RangeInclusive<Pixels>) -> Self {
        self.limits = limits;
        self
    }

    /// Reserve space for the second pane.
    pub fn min_secondary(mut self, size: Pixels) -> Self {
        self.reserve = size;
        self
    }

    /// Animate the first pane to a fixed size, such as an icon rail. Pass the
    /// current flag every frame. The expanded position is preserved during the transition.
    pub fn collapsed(mut self, collapsed: bool, size: Pixels) -> Self {
        self.collapse = Some((collapsed, size));
        self
    }

    /// Name the pane being adjusted for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Receive a proposed size. Store it and notify the view to accept it.
    pub fn on_resize(mut self, change: impl Fn(&Pixels, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl Styled for Resizable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Resizable {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut split = Splitter::new(self.axis, self.position, self.limits, self.reserve);
        if let Some((collapsed, size)) = self.collapse {
            let expansion = Transition::new(cx.theme().motion_tokens().duration_panel).phase(
                (self.id.clone(), "expansion"),
                !collapsed,
                window,
                cx,
            );
            if collapsed || expansion.0 < 1. {
                split = split.collapsed(size, expansion);
                self.change = None;
            }
        }
        let (root, first, second) = split.panes();
        let enabled = self.change.is_some();
        let handle = split.handle((self.id.clone(), "divider").into(), self.change, window, cx);
        let handle = style_handle(handle, self.axis, self.label, enabled, cx);
        root.id(self.id)
            .size_full()
            .overflow_hidden()
            .map(crate::overrides(&self.style))
            .child(first.child(self.first))
            .child(
                second
                    .child(div().flex().size_full().overflow_hidden().child(self.second))
                    .child(handle),
            )
    }
}

fn style_handle(
    handle: Stateful<Div>,
    axis: Axis,
    label: Option<SharedString>,
    enabled: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let hit_size = theme.metrics().splitter_hit_size;
    let half = hit_size / 2.;
    let accent = theme.ring;
    let border = theme.border;
    let line = div().absolute().bg(border);
    let handle = handle
        .aria_label(label.unwrap_or_else(|| tr("resizable.handle").into()))
        .absolute()
        .when(enabled, |h| {
            h.hover(move |s| s.bg(accent.opacity(0.2)))
                .focus_visible(move |s| s.bg(accent))
        });
    // The hit area straddles both panes without taking space from either one.
    match axis {
        Axis::Horizontal => handle
            .top_0()
            .left(-half)
            .w(hit_size)
            .h_full()
            .when(enabled, |h| h.cursor_col_resize())
            .child(line.left(half).w(px(1.)).h_full()),
        Axis::Vertical => handle
            .left_0()
            .top(-half)
            .h(hit_size)
            .w_full()
            .when(enabled, |h| h.cursor_row_resize())
            .child(line.top(half).h(px(1.)).w_full()),
    }
}

mod group;
pub use group::{ResizableGroup, ResizablePanel};

#[cfg(test)]
mod tests;
