//! A single controlled disclosure with a named trigger.

use crate::icon::DirectionIcons as _;
use crate::{ActiveTheme as _, Icon, LayoutDirection, Sizable, Size, focus_ring, focus_visible};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{cell::Cell, rc::Rc};
use treen_base::{OnToggle, Pressable, disclosure};

/// A button that shows or hides its children. Closed content is unmounted by default.
/// Wrap expensive child construction in `when(open, ...)` to skip building it too.
/// [`Sizable`] sets the trigger size. [`Self::direction`] overrides the app's
/// layout direction for the default header and text alignment.
///
/// ```
/// use gpui::ParentElement;
/// use treen_ui::Collapsible;
///
/// let section = Collapsible::new("details", "Details")
///     .open(true)
///     .on_open_change(|&open, _, _| println!("{open}"))
///     .child("Last edited yesterday");
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Collapsible {
    id: ElementId,
    header: Header,
    size: Size,
    direction: Option<LayoutDirection>,
    reveal: Reveal,
    open: bool,
    disabled: bool,
    change: Option<OnToggle>,
    children: Vec<AnyElement>,
    style: Option<Box<StyleRefinement>>,
}

impl Collapsible {
    /// Create a closed section with a stable ID and a visible label.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            header: Header::new(label.into()),
            size: Size::default(),
            direction: None,
            reveal: Reveal::default(),
            open: false,
            disabled: false,
            change: None,
            children: Vec::new(),
            style: None,
        }
    }

    /// Replace the trigger contents, including the arrow. Supply non-interactive
    /// elements. The surrounding button retains its label, keyboard and focus behavior.
    pub fn trigger(mut self, content: impl IntoElement) -> Self {
        self.header.custom = Some(content.into_any_element());
        self
    }

    /// Show a leading icon with the default title and chevron.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.header.icon = Some(icon.into());
        self
    }

    /// Override the application's layout direction for this control.
    pub fn direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Animate height changes unless the host reduces motion.
    pub fn animated(mut self, animated: bool) -> Self {
        self.reveal.animated = animated;
        self
    }

    /// Preserve the subtree's layout state while hiding it from input and accessibility.
    pub fn keep_mounted(mut self, keep: bool) -> Self {
        self.reveal.keep = keep;
        self
    }

    /// Display the panel when true.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Disable the trigger without changing the current expansion.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Request expansion or collapse. The owner decides whether to apply the new state.
    pub fn on_open_change(mut self, change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl Sizable for Collapsible {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Collapsible {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

pub(crate) struct Header {
    accordion: bool,
    label: SharedString,
    pub icon: Option<Icon>,
    pub title: Option<AnyElement>,
    pub title_style: Option<Box<StyleRefinement>>,
    pub hover_style: Option<Box<StyleRefinement>>,
    custom: Option<AnyElement>,
}

impl Header {
    pub(crate) fn accordion(label: SharedString) -> Self {
        Self {
            accordion: true,
            ..Self::new(label)
        }
    }

    pub(crate) fn new(label: SharedString) -> Self {
        Self {
            accordion: false,
            label,
            icon: None,
            title: None,
            title_style: None,
            hover_style: None,
            custom: None,
        }
    }

    pub(crate) fn panel(&self, panel: Stateful<Div>) -> Stateful<Div> {
        panel.aria_label(self.label.clone()).flex_none().flex().flex_col()
    }

    pub(crate) fn render(
        self,
        mut button: Pressable,
        open: bool,
        size: Size,
        direction: LayoutDirection,
        window: &mut Window,
        cx: &mut App,
    ) -> Pressable {
        let disabled = button.is_disabled();
        let ringed = focus_visible(button.focus_handle(window, cx), window);
        let t = cx.theme();
        let button = button
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .w_full()
            .min_h(size.control_height(t))
            .rounded(size.control_radius(t))
            .when(ringed, |s| s.shadow(focus_ring(cx)))
            .when(disabled, |b| {
                b.opacity(t.tokens().disabled_opacity).cursor_not_allowed()
            })
            .when(!disabled, |b| {
                b.cursor_pointer().hover(|s| match self.hover_style {
                    Some(style) => *style,
                    None if self.accordion => s.underline(),
                    None => s.bg(t.muted),
                })
            });
        if let Some(custom) = self.custom {
            return button.child(custom);
        }
        let arrow = direction.disclosure(open);
        let (icon_size, padding_y) = match size {
            Size::Large if self.accordion => (Size::Medium, t.space().s12),
            Size::Medium if self.accordion => (Size::Medium, t.space().s10),
            Size::XSmall => (Size::XSmall, t.space().s2),
            Size::Small => (Size::Small, t.space().s2),
            Size::Large => (Size::Medium, t.space().s4),
            _ => (Size::Small, t.space().s4),
        };
        let mut button = button
            .when(direction.is_rtl(), |b| b.flex_row_reverse())
            .when_else(
                self.accordion,
                |b| {
                    b.border_1()
                        .border_color(gpui::transparent_black())
                        .line_height(rems(1.25))
                },
                |b| b.px(size.icon_padding(t)),
            )
            .py(padding_y)
            .gap(size.icon_padding(t))
            .text_size(size.control_text_size(t))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.foreground);
        if let Some(style) = self.title_style {
            button.style().refine(&style);
        }
        button
            .children(self.icon.map(|icon| icon.with_size(icon_size)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.title.unwrap_or_else(|| self.label.into_any_element())),
            )
            .child(Icon::new(arrow).with_size(icon_size).text_color(t.muted_foreground))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Reveal {
    pub animated: bool,
    pub keep: bool,
}

impl Default for Reveal {
    fn default() -> Self {
        Self {
            animated: true,
            keep: false,
        }
    }
}

impl Reveal {
    // Measure natural height in the normal layout pass. On close drop the
    // interactive region immediately and animate its remaining space.
    pub(crate) fn render(
        self,
        id: ElementId,
        panel: Option<Stateful<Div>>,
        children: Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let open = panel.is_some();
        let body = match panel {
            Some(panel) => Some(panel.children(children)),
            None if self.keep => Some(div().id((id.clone(), "panel")).hidden().children(children)),
            None => None,
        }
        .map(IntoElement::into_any_element);
        if !self.animated || cx.reduce_motion() {
            return body;
        }
        let duration = cx.theme().motion_tokens().duration_panel;
        let phase = crate::animation::toggle_phase(id.clone(), open, duration, window, cx);
        if !open && phase.0 == 0. {
            return body;
        }
        #[derive(Default, Clone)]
        struct Height(Rc<Cell<Pixels>>);
        let Height(height) = window.with_global_id(id, |id, w| {
            w.with_element_state(id, |last: Option<Height>, _| {
                let state = last.unwrap_or_default();
                (state.clone(), state)
            })
        });
        let visible = phase.interpolate(Pixels::ZERO, height.get());
        let body = if open {
            body.map(|inner| MeasuredPanel { inner, height }.into_any_element())
        } else {
            body
        };
        if open && phase.0 == 1. {
            return body;
        }
        Some(
            div()
                .flex_none()
                .w_full()
                .h(visible)
                .overflow_hidden()
                .children(body)
                .into_any_element(),
        )
    }
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (button, panel) = disclosure(self.id.clone(), self.open, self.disabled, self.change, window, cx);
        let panel = panel.map(|panel| self.header.panel(panel).pt(cx.theme().space().s4));
        let direction = self.direction.unwrap_or_else(|| LayoutDirection::global(cx));
        let mut root = div()
            .id(self.id.clone())
            .w_full()
            .flex()
            .flex_col()
            .when(self.direction.is_some() || direction.is_rtl(), |s| {
                s.text_align(direction.text_align())
            });
        if let Some(style) = self.style {
            root.style().refine(&style);
        }
        root.child(self.header.render(button, self.open, self.size, direction, window, cx))
            .children(self.reveal.render(self.id, panel, self.children, window, cx))
    }
}

// Reuse the panel's layout node. Its natural height includes padding and
// remains available during prepaint, even when an ancestor clips the panel.
struct MeasuredPanel {
    inner: AnyElement,
    height: Rc<Cell<Pixels>>,
}

impl Element for MeasuredPanel {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.inner.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.height.set(bounds.size.height);
        self.inner.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::Collapsible;
    use crate::{
        Button,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{Context, IntoElement, Modifiers, ParentElement, Render, Styled, Window, div, point, px};

    #[derive(Default)]
    struct Section {
        open: bool,
        disabled: bool,
        requests: Vec<bool>,
    }

    impl Render for Section {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(260.))
                .child(
                    Collapsible::new("options", "Options")
                        .open(self.open)
                        .disabled(self.disabled)
                        .on_open_change(cx.listener(|this, &open, _, _| this.requests.push(open)))
                        .child(Button::new("inner").label("Apply")),
                )
                .child(Button::new("next").label("Next"))
        }
    }

    #[test]
    fn the_owner_accepts_or_rejects_each_request_and_hidden_controls_leave_the_tree() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Section::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(point(px(12.), px(12.)), Modifiers::default());
        press(cx, "space");
        let trigger = cx.update(|w, cx| {
            assert_eq!(view.read(cx).requests, [true, true]);
            w.focused(cx).unwrap()
        });
        for open in [true, false] {
            view.update(cx, |section, cx| {
                section.open = open;
                cx.notify();
            });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                let button = nodes
                    .values()
                    .map(|n| &n["aria"])
                    .find(|a| a["label"] == "Options" && a["role"] == "Button")
                    .unwrap();
                assert_eq!(button["expanded"], open);
                let actions = button["on_action"].as_array().unwrap();
                assert!(actions.iter().any(|a| a == if open { "Collapse" } else { "Expand" }));
                assert_eq!(nodes.values().any(|n| n["aria"]["label"] == "Apply"), open);
                assert!(trigger.is_focused(w));
                if open {
                    w.focus_next(cx);
                    assert!(!trigger.is_focused(w));
                }
            });
        }
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).requests, [true, true, true]));
    }

    #[test]
    fn disabled_open_section_keeps_its_children_and_skips_the_trigger() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Section {
            open: true,
            disabled: true,
            ..Default::default()
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let tree = accessibility_nodes(w);
            assert!(tree.values().any(|n| n["aria"]["role"] == "Button"
                && n["aria"]["on_action"].is_null()
                && n["aria"]["expanded"] == true));
            assert!(tree.values().any(|n| n["aria"]["label"] == "Apply"));
        });
        cx.simulate_click(point(px(14.), px(14.)), Modifiers::default());
        press(cx, "enter");
        cx.update(|_, cx| assert!(view.read(cx).requests.is_empty()));
    }

    #[test]
    fn retained_content_keeps_its_state_but_leaves_tab_order_and_the_accessibility_tree() {
        use gpui::{App, RenderOnce};
        use std::{cell::Cell, rc::Rc};
        #[derive(IntoElement)]
        struct Counter(Rc<Cell<usize>>);
        impl RenderOnce for Counter {
            fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
                w.use_keyed_state("draft", cx, |_, _| self.0.set(self.0.get() + 1));
                Button::new("inside").label("Inside")
            }
        }
        struct Host(bool, Rc<Cell<usize>>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(
                        Collapsible::new("custom", "Info")
                            .trigger(div().child("Custom"))
                            .keep_mounted(true)
                            .open(self.0)
                            .on_open_change(cx.listener(|this, &v, _, cx| {
                                this.0 = v;
                                cx.notify();
                            }))
                            .child(Counter(self.1.clone())),
                    )
                    .child(Button::new("next").label("Next"))
            }
        }
        let mut app = themed_app();
        let count = Rc::<Cell<usize>>::default();
        let (_, cx) = app.add_window_view(|_, _| Host(true, count.clone()));
        cx.simulate_accessibility_activation();
        let (head, inside) = cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
            let head = w.focused(cx).unwrap();
            w.focus_next(cx);
            let inner = w.focused(cx).unwrap();
            head.focus(w, cx);
            (head, inner)
        });
        press(cx, "space");
        cx.update(|w, cx| {
            assert!(!accessibility_nodes(w).values().any(|n| n["aria"]["label"] == "Inside"));
            w.focus_next(cx);
            assert!(!inside.is_focused(w));
            assert!(!head.is_focused(w));
            head.focus(w, cx);
        });
        press(cx, "space");
        cx.update(|w, cx| {
            assert!(accessibility_nodes(w).values().any(|n| n["aria"]["label"] == "Inside"));
            w.focus_next(cx);
            assert!(inside.is_focused(w));
        });
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn measured_reveal_reverses_without_jumping_and_honors_reduced_motion() {
        use crate::ActiveTheme as _;
        use std::{cell::Cell, rc::Rc};
        struct Host(bool, Rc<Cell<gpui::Pixels>>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let h = self.1.clone();
                div()
                    .on_children_prepainted(move |b, _, _| h.set(b[0].size.height))
                    .child(
                        Collapsible::new("settings", "Settings")
                            .open(self.0)
                            .child(div().h(px(96.))),
                    )
            }
        }
        let mut app = themed_app();
        let height = Rc::<Cell<gpui::Pixels>>::default();
        let (view, cx) = app.add_window_view(|_, _| Host(false, height.clone()));
        let clock = cx.executor();
        let half = cx.update(|_, cx| cx.theme().motion_tokens().duration_panel / 2);
        let mut draw = |open, reduced| {
            cx.update(|w, cx| {
                cx.set_reduce_motion(reduced);
                view.update(cx, |v, _| v.0 = open);
                w.refresh();
                w.draw(cx).clear(cx);
                height.get()
            })
        };
        let closed = draw(false, false);
        assert_eq!(draw(true, false), closed);
        clock.advance_clock(half);
        let mid = draw(true, false);
        assert!(mid > closed);
        assert_eq!(draw(false, false), mid);
        clock.advance_clock(half);
        assert!(draw(false, false) < mid);
        let full = draw(true, true);
        assert!(full > mid);
        assert_eq!(draw(false, true), closed);

        // The settled panel has no clipping wrapper. Its measured height must
        // still be available when the next closing transition starts.
        assert_eq!(draw(true, false), full);
        assert_eq!(draw(false, false), full);
        clock.advance_clock(half);
        let closing = draw(false, false);
        assert!(closing > closed && closing < full);
        clock.advance_clock(half);
        assert_eq!(draw(false, false), closed);
    }
}
