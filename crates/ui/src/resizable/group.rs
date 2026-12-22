//! Multi-pane layouts controlled by the host.

use super::style_handle;
use gpui::{prelude::FluentBuilder as _, *};
use std::{ops::RangeInclusive, rc::Rc};
use treen_base::{OnPanelResize, PanelGroup, PanelSize};

/// One pane identified independently of its position or visibility.
pub struct ResizablePanel {
    id: ElementId,
    content: AnyElement,
    weight: f32,
    limits: RangeInclusive<Pixels>,
    visible: bool,
    label: Option<SharedString>,
}

impl ResizablePanel {
    /// A visible, flexible pane with unit weight.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            weight: 1.,
            limits: px(0.)..=Pixels::MAX,
            visible: true,
            label: None,
        }
    }

    /// Share of the space left after fixed panels. Defaults to one.
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Constrain the width or height in logical pixels.
    pub fn limits(mut self, limits: RangeInclusive<Pixels>) -> Self {
        self.limits = limits;
        self
    }

    /// Keep this pane at a fixed size while its neighbors resize.
    pub fn fixed(self, size: Pixels) -> Self {
        self.limits(size..=size)
    }

    /// Hidden panes keep their weights and indices but leave the layout and focus chain.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Name the divider immediately before this pane.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// A row or column of panes. Use stable IDs and keep the weights in host state.
/// Dragging a divider transfers space between the nearest flexible panes.
///
/// ```
/// use gpui::{div, px};
/// use treen_ui::{ResizableGroup, ResizablePanel};
///
/// let panes = ResizableGroup::new("workspace")
///     .panel(ResizablePanel::new("rail", div()).fixed(px(48.)))
///     .panel(ResizablePanel::new("editor", div()).weight(2.))
///     .panel(ResizablePanel::new("preview", div()).weight(1.))
///     .on_resize(|weights, _, _| println!("{weights:?}"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ResizableGroup {
    id: ElementId,
    axis: Axis,
    panels: Vec<ResizablePanel>,
    change: Option<OnPanelResize>,
    style: StyleRefinement,
}

impl ResizableGroup {
    /// Create an empty horizontal group.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            panels: Vec::new(),
            change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Stack panels vertically or arrange them side by side.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Append one panel.
    pub fn panel(mut self, panel: ResizablePanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Append a dynamic list of panels in display order.
    pub fn panels(mut self, panels: impl IntoIterator<Item = ResizablePanel>) -> Self {
        self.panels.extend(panels);
        self
    }

    /// Receive weights in declaration order. Hidden and fixed entries keep their values.
    pub fn on_resize(mut self, change: impl Fn(&[f32], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl Styled for ResizableGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ResizableGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let axis = self.axis;
        let group = PanelGroup::new(
            axis,
            self.panels
                .iter()
                .map(|p| PanelSize::new(p.weight, p.limits.clone(), p.visible)),
        );
        let root = div()
            .id(self.id.clone())
            .size_full()
            .flex()
            .overflow_hidden()
            .when(axis == Axis::Vertical, |s| s.flex_col())
            .map(crate::overrides(&self.style));
        window.with_global_id(self.id, |_, w| {
            let visible = self.panels.into_iter().enumerate().filter(|(_, p)| p.visible);
            root.children(visible.enumerate().map(|(position, (i, p))| {
                let mut pane = group
                    .pane(i)
                    .id(p.id.clone())
                    .child(div().flex().size_full().overflow_hidden().child(p.content));
                if position > 0 {
                    let enabled = self.change.is_some() && group.adjustable(i);
                    let handle = group.divider(i, (p.id, "divider").into(), self.change.clone(), w, cx);
                    pane = pane.child(style_handle(handle, axis, p.label, enabled, cx));
                }
                pane
            }))
        })
    }
}
