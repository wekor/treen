//! Ordered steps with a current position and optional descriptions. The compact layout uses numbered
//! markers. The full layout uses icons. Interactive steps use [`Pressable`] for activation and focus.
//! A vertical stepper places wrapping descriptions and custom content beside the markers.

use std::rc::Rc;
use treen_base::Pressable;
use treen_base::stepper::{self, StepStatus};
use treen_theme::StatusColor;

use crate::{ActiveTheme as _, Icon, Sizable, Size, tr};
use gpui::prelude::FluentBuilder;
use gpui::*;

type OnSelect = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

const DEFAULT_MARKER: Pixels = px(44.);
const CONNECTOR_THICKNESS: Pixels = px(2.);
// The current step stays highlighted independently of keyboard focus.
const CURRENT_STEP_SPREAD: Pixels = px(4.);
// Keeps a vertical connector clear of the current step's highlight.
const VERTICAL_CONNECTOR_GAP: Pixels = px(6.);

/// An ordered sequence of steps with a controlled current index.
///
/// [`Sizable`] sets the marker size for every step on either axis. Extra small
/// and small use compact 20 and 24 px disks. Medium (default) and large use
/// 44 and 52 px icon markers. Passing pixels sets the side of an icon marker.
#[derive(IntoElement)]
#[must_use]
pub struct Stepper {
    id: ElementId,
    items: Vec<StepperItem>,
    step: usize,
    size: Size,
    axis: Axis,
    on_select: Option<OnSelect>,
}

impl Stepper {
    /// Create an empty stepper with the first step selected.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            step: 0,
            size: Size::Medium,
            axis: Axis::Horizontal,
            on_select: None,
        }
    }

    /// Set the zero-based current step. An index past the end completes every non-failed step.
    pub fn selected_index(mut self, index: usize) -> Self {
        self.step = index;
        self
    }

    /// Append steps in display order.
    pub fn items(mut self, items: impl IntoIterator<Item = StepperItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Append a step to the sequence.
    pub fn item(mut self, item: StepperItem) -> Self {
        self.items.push(item);
        self
    }

    /// Lay the steps out horizontally (the default) or vertically.
    ///
    /// With [`Self::on_select`], the entire vertical step header activates the step, including
    /// the marker, title and description. Children below the header keep their own controls.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Receive the zero-based step index on activation, including reselection.
    pub fn on_select(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl Sizable for Stepper {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

/// A step with a title, optional icon and supporting text.
pub struct StepperItem {
    icon: Option<Icon>,
    title: SharedString,
    description: Option<SharedString>,
    disabled: bool,
    error: bool,
    children: Vec<AnyElement>,
}

impl Default for StepperItem {
    fn default() -> Self {
        Self::new()
    }
}

impl StepperItem {
    /// Create a step without a title or description.
    pub fn new() -> Self {
        Self {
            icon: None,
            title: SharedString::default(),
            description: None,
            disabled: false,
            error: false,
            children: Vec::new(),
        }
    }

    /// Set the step icon. In the compact layout the icon replaces the step number.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Set the text identifying this step.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the detail below the title. A vertical stepper wraps it in both layouts.
    /// A horizontal stepper shows it only in the full layout.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    /// Prevent activation of this step.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Mark a failed step independently of the selected index.
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    fn describe<E: StatefulInteractiveElement>(&self, element: E, index: usize, status: StepStatus) -> E {
        let label = if self.title.is_empty() {
            (index + 1).to_string().into()
        } else {
            self.title.clone()
        };
        let state_label = tr(match status {
            StepStatus::Completed => "stepper.completed",
            StepStatus::Current => "stepper.current",
            StepStatus::Failed => "stepper.failed",
            StepStatus::Upcoming => "stepper.upcoming",
        });
        let description: SharedString = match &self.description {
            Some(detail) => format!("{state_label} · {detail}").into(),
            None => state_label.into(),
        };
        element.aria_label(label).aria_description(description)
    }
}

impl FluentBuilder for StepperItem {}

impl ParentElement for StepperItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let accessible = window.is_a11y_active();
        let count = self.items.len();
        let selected = self.step;
        let on_select = self.on_select;
        let vertical = self.axis == Axis::Vertical;
        let size = StepSize::new(self.size);
        stepper::root(self.id, on_select.is_some())
            .w_full()
            .flex()
            .when(vertical, |root| root.flex_col())
            .children(self.items.into_iter().enumerate().map(|(i, mut item)| {
                let status = StepStatus::at(i, selected, item.error);
                let last = i + 1 == count;
                let id = ("stepper-step", i);
                // Keep the button at the same ID path when the axis changes.
                if let Some(on_select) = on_select.clone() {
                    let button = Pressable::new(id)
                        .line_height(phi())
                        .cursor_pointer()
                        .focus_visible(|s| s.shadow(crate::focus_ring(cx)))
                        .disabled(item.disabled)
                        .when(accessible, |button| item.describe(button, i, status))
                        .when(item.disabled, |b| b.cursor_default())
                        .on_click(move |_, window, cx| on_select(&i, window, cx));
                    if vertical {
                        let body = vertical_body(i, size, &mut item, cx);
                        let header = vertical_header(button, size, i, item, status, cx);
                        return vertical_step(div(), size, header, body, status, last, cx);
                    }
                    return draw_step(button, size, i, item, status, last, cx).into_any_element();
                }

                item.disabled = true;
                // Keep the child ID path stable when an accessibility client connects.
                let entry = (accessible || !item.children.is_empty()).then(|| {
                    div().id(id).when(accessible, |entry| {
                        let entry = stepper::list_item(entry, i, count);
                        item.describe(entry, i, status)
                    })
                });
                if vertical {
                    let body = vertical_body(i, size, &mut item, cx);
                    let header = vertical_header(div(), size, i, item, status, cx);
                    return match entry {
                        Some(entry) => vertical_step(entry, size, header, body, status, last, cx),
                        None => vertical_step(div(), size, header, body, status, last, cx),
                    };
                }
                match entry {
                    Some(entry) => draw_step(entry, size, i, item, status, last, cx).into_any_element(),
                    None => draw_step(div(), size, i, item, status, last, cx).into_any_element(),
                }
            }))
    }
}

#[derive(Clone, Copy)]
struct StepSize {
    marker: Pixels,
    icon: Size,
    title: Rems,
    detail: Rems,
    compact: bool,
}

impl StepSize {
    fn new(size: Size) -> Self {
        let (marker, title, detail) = match size {
            Size::XSmall => (px(20.), rems(0.75), rems(0.75)),
            Size::Small => (px(24.), rems(0.875), rems(0.875)),
            Size::Medium => (DEFAULT_MARKER, rems(1.), rems(0.875)),
            Size::Large => (px(52.), rems(1.125), rems(1.)),
            Size::Size(side) => (side.max(px(0.)), rems(1.), rems(0.875)),
        };
        Self {
            marker,
            icon: match size {
                // Explicit pixels describe the marker, not the glyph inside it.
                Size::Size(_) => Size::Size(marker * (16. / DEFAULT_MARKER.as_f32())),
                preset => preset,
            },
            title,
            detail,
            compact: matches!(size, Size::XSmall | Size::Small),
        }
    }

    fn connector_color(self, status: StepStatus, cx: &App) -> Hsla {
        let t = cx.theme();
        match status {
            StepStatus::Completed => t.primary,
            _ if self.compact => t.muted,
            _ => t.border,
        }
    }
}

/// Render the marker beside the title and description of a vertical step.
fn vertical_header<E: Styled + InteractiveElement + ParentElement>(
    mut header: E,
    size: StepSize,
    i: usize,
    item: StepperItem,
    status: StepStatus,
    cx: &App,
) -> E {
    let t = cx.theme();
    let marker = if size.compact {
        disk(size, i, item.icon, status, item.disabled, cx)
    } else {
        indicator(size, item.icon, status, cx).flex_none()
    };
    let mut title = div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(size.title)
        .when(status == StepStatus::Current, |d| d.text_color(t.primary));
    if !item.disabled {
        let group = SharedString::from(format!("stepper-{i}"));
        header = header.group(group.clone());
        title = title.group_hover(group, |s| s.underline());
    }
    let text = div()
        .flex_1()
        .min_w_0()
        .min_h(size.marker)
        .flex()
        .flex_col()
        .justify_center()
        .children((!item.title.is_empty()).then(|| title.child(item.title)))
        .children(item.description.map(|detail| {
            div()
                .text_size(size.detail)
                .text_color(t.muted_foreground)
                .child(detail)
        }));
    header
        .flex()
        .items_start()
        .gap(t.space().s12)
        .rounded(t.radius().r8)
        .child(marker)
        .child(text)
}

// Scope custom controls separately from the header and from every other step's controls.
fn vertical_body(i: usize, size: StepSize, item: &mut StepperItem, cx: &App) -> Option<Stateful<Div>> {
    let space = cx.theme().space();
    (!item.children.is_empty()).then(|| {
        div()
            .id(("stepper-body", i))
            .pl(size.marker + space.s12)
            .pt(space.s8)
            .flex()
            .flex_col()
            .items_start()
            .gap(space.s8)
            .children(std::mem::take(&mut item.children))
    })
}

/// Stack a vertical step's header over its content and draw the line to the next marker.
fn vertical_step<E: Styled + ParentElement + IntoElement>(
    step: E,
    size: StepSize,
    header: impl IntoElement,
    body: Option<Stateful<Div>>,
    status: StepStatus,
    last: bool,
    cx: &App,
) -> AnyElement {
    let t = cx.theme();
    let marker = size.marker;
    let line = (!last).then(|| {
        div()
            .absolute()
            .left((marker - CONNECTOR_THICKNESS) * 0.5)
            .top(marker + VERTICAL_CONNECTOR_GAP)
            .bottom(VERTICAL_CONNECTOR_GAP)
            .w(CONNECTOR_THICKNESS)
            .bg(size.connector_color(status, cx))
    });
    step.relative()
        .flex()
        .flex_col()
        .when(!last, |step| step.pb(t.space().s24))
        .children(line)
        .child(header)
        .children(body)
        .into_any_element()
}

/// Render the bordered icon marker of the full layout.
fn indicator(size: StepSize, icon: Option<Icon>, status: StepStatus, cx: &App) -> Div {
    let t = cx.theme();
    let (edge, fill, glyph) = match status {
        StepStatus::Completed => (t.primary, t.primary, t.primary_foreground),
        StepStatus::Current => (t.primary, t.background, t.primary),
        StepStatus::Failed => (
            t.destructive,
            t.status(StatusColor::Destructive).soft,
            t.status(StatusColor::Destructive).text,
        ),
        StepStatus::Upcoming => (t.strong_border(), t.background, t.muted_foreground),
    };
    div()
        .size(size.marker)
        .rounded(t.radius().r14)
        .border_1()
        .border_color(edge)
        .bg(fill)
        .text_color(glyph)
        .flex()
        .items_center()
        .justify_center()
        .when(status == StepStatus::Current, |d| {
            d.shadow(vec![
                BoxShadow::new(px(0.), px(0.), edge.opacity(0.14)).spread_radius(CURRENT_STEP_SPREAD),
            ])
        })
        .children(icon.map(|icon| icon.with_size(size.icon)))
}

/// Render the numbered marker of the compact layout.
fn disk(size: StepSize, i: usize, icon: Option<Icon>, status: StepStatus, disabled: bool, cx: &App) -> Div {
    let t = cx.theme();
    let hover = t.secondary_hover();
    div()
        .size(size.marker)
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .map(|d| match status {
            StepStatus::Completed | StepStatus::Current => d.bg(t.primary).text_color(t.primary_foreground),
            StepStatus::Failed => d
                .bg(t.status(StatusColor::Destructive).soft)
                .text_color(t.status(StatusColor::Destructive).text),
            StepStatus::Upcoming => d.bg(t.muted).text_color(t.muted_foreground),
        })
        .when(status == StepStatus::Upcoming && !disabled, |d| {
            d.hover(move |d| d.bg(hover))
        })
        .child(match icon {
            Some(icon) => icon.with_size(size.icon).into_any_element(),
            None => div().child((i + 1).to_string()).into_any_element(),
        })
}

fn draw_step<E: Styled + InteractiveElement + ParentElement>(
    button: E,
    size: StepSize,
    i: usize,
    item: StepperItem,
    status: StepStatus,
    last: bool,
    cx: &App,
) -> E {
    let t = cx.theme();
    let line = (!last).then(|| {
        let gap = if size.compact { t.space().s4 } else { t.space().s12 };
        div()
            .absolute()
            .top((size.marker - CONNECTOR_THICKNESS) * 0.5)
            .left(relative(0.5))
            .right(relative(-0.5))
            .mx(size.marker * 0.5 + gap)
            .h(CONNECTOR_THICKNESS)
            .bg(size.connector_color(status, cx))
    });
    let mut button = button
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .children(line);
    if size.compact {
        return button
            .gap(t.space().s8)
            .text_size(size.title)
            .child(disk(size, i, item.icon, status, item.disabled, cx))
            .children((item.children.is_empty() && !item.title.is_empty()).then_some(item.title))
            .children(item.children);
    }

    let indicator = indicator(size, item.icon, status, cx);
    let mut title = div()
        .text_size(size.title)
        .font_weight(FontWeight::SEMIBOLD)
        .when(status == StepStatus::Current, |d| d.text_color(t.primary));
    if !item.disabled {
        let group = SharedString::from(format!("stepper-{i}"));
        button = button.group(group.clone());
        title = title.group_hover(group, |s| s.underline());
    }
    button
        .px(t.space().s12)
        .text_center()
        .gap(t.space().s4)
        .child(div().mb(t.space().s8).child(indicator))
        .child(title.child(item.title))
        // Reserve a line for missing descriptions to keep titles aligned.
        .child(
            div()
                .text_size(size.detail)
                .text_color(t.muted_foreground)
                .child(item.description.unwrap_or_else(|| "\u{a0}".into())),
        )
}

#[cfg(test)]
mod tests {
    use super::{Stepper, StepperItem};
    use crate::{
        ActiveTheme as _, Button, Pressable, Sizable as _, Size,
        tests::{accessibility_nodes, press, themed_app},
        tr,
    };
    use gpui::{
        Axis, Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement, Render,
        StatefulInteractiveElement as _, Styled as _, Window, div, px, size,
    };

    #[test]
    fn sized_steps_keep_connectors_centered_and_content_clear_of_the_marker() {
        struct Sample {
            axis: Axis,
            size: Size,
            selected: Option<usize>,
        }

        impl Render for Sample {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let mut first = StepperItem::new().title("First");
                if self.axis == Axis::Vertical {
                    first = first.child(div().size(px(8.)).debug_selector(|| "note".into()));
                }
                div().w(px(360.)).child(
                    Stepper::new("steps")
                        .axis(self.axis)
                        .with_size(self.size)
                        .selected_index(1)
                        .items([first, StepperItem::new().title("Second")])
                        .on_select(cx.listener(|s, &index, _, _| s.selected = Some(index))),
                )
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Sample {
            axis: Axis::Horizontal,
            size: Size::Medium,
            selected: None,
        });
        for (preset, side) in [
            (Size::XSmall, 20.),
            (Size::Small, 24.),
            (Size::Medium, 44.),
            (Size::Large, 52.),
            (px(36.).into(), 36.),
        ] {
            for axis in [Axis::Horizontal, Axis::Vertical] {
                let marker = cx.update(|w, cx| {
                    view.update(cx, |s, cx| {
                        s.axis = axis;
                        s.size = preset;
                        s.selected = None;
                        cx.notify();
                    });
                    w.draw(cx).clear(cx);
                    let quads = w.painted_quads();
                    let filled = quads
                        .iter()
                        .filter(|q| q.background.as_solid() == Some(cx.theme().primary))
                        .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())));
                    let marker = filled.clone().find(|b| b.size.width == b.size.height).unwrap();
                    let line = filled.clone().find(|b| b.size.width != b.size.height).unwrap();
                    assert_eq!(marker.size, size(px(side), px(side)), "{preset:?} {axis:?}");
                    if axis == Axis::Horizontal {
                        assert_eq!(line.center().y, marker.center().y);
                        assert!(line.left() > marker.right());
                    } else {
                        assert_eq!(line.center().x, marker.center().x);
                        assert!(line.top() > marker.bottom());
                    }
                    marker
                });
                if axis == Axis::Vertical {
                    assert_eq!(cx.debug_bounds("note").unwrap().left(), marker.right() + px(12.));
                }
                cx.simulate_click(marker.center(), Modifiers::default());
                cx.update(|_, cx| assert_eq!(view.read(cx).selected, Some(0)));
            }
        }
    }

    #[test]
    fn an_empty_stepper_has_no_items_or_actions() {
        struct Empty;
        impl Render for Empty {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Stepper::new("empty").selected_index(usize::MAX)
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Empty);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert!(nodes.values().any(|node| node["aria"]["role"] == "List"));
            assert!(
                !nodes
                    .values()
                    .any(|node| matches!(node["aria"]["role"].as_str(), Some("ListItem" | "Button")))
            );
        });
    }

    #[derive(Default)]
    struct Steps(Vec<usize>);

    impl Render for Steps {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Stepper::new("read-only").selected_index(1).items([
                    StepperItem::new().title("Pick"),
                    StepperItem::new().title("Send").description("By email"),
                    StepperItem::new().title("Confirm").error(true),
                    StepperItem::new().title("Finish"),
                ]))
                .child(
                    Stepper::new("interactive")
                        .small()
                        .items([
                            StepperItem::new().title("Locked").disabled(true),
                            StepperItem::new().title("Open"),
                        ])
                        .on_select(cx.listener(|this, index: &usize, _, _| this.0.push(*index))),
                )
        }
    }

    #[test]
    fn static_steps_announce_progress_without_adding_focus_stops() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Steps::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let list = nodes
                .values()
                .find(|n| n["aria"]["role"] == "List")
                .expect("steps list");
            let steps = list["children"].as_array().unwrap();
            assert_eq!(steps.len(), 4);
            for (i, (label, status)) in [
                ("Pick", "stepper.completed"),
                ("Send", "stepper.current"),
                ("Confirm", "stepper.failed"),
                ("Finish", "stepper.upcoming"),
            ]
            .into_iter()
            .enumerate()
            {
                let step = &nodes[steps[i].as_str().unwrap()]["aria"];
                assert_eq!(step["role"], "ListItem");
                assert_eq!(step["label"], label);
                assert_eq!(step["position_in_set"], i + 1);
                assert_eq!(step["size_of_set"], steps.len());
                let description = step["description"].as_str().unwrap();
                assert!(description.contains(tr(status)));
                if i == 1 {
                    assert!(description.contains("By email"));
                }
            }
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == "Open")
            );
            w.focus_next(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, [1]));
    }

    #[test]
    fn enabling_accessibility_preserves_child_focus_in_read_only_steps() {
        struct Editor {
            axis: Axis,
            edits: usize,
        }

        impl Render for Editor {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let edit = Button::new("edit")
                    .label("Edit")
                    .on_click(cx.listener(|this, _, _, _| this.edits += 1));
                Stepper::new("setup")
                    .axis(self.axis)
                    .small()
                    .item(StepperItem::new().title("Access").child(edit))
            }
        }

        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut app = themed_app();
            let (view, cx) = app.add_window_view(|_, _| Editor { axis, edits: 0 });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert!(!w.is_a11y_active());
                w.focus_next(cx);
            });
            press(cx, "enter");
            cx.update(|_, cx| assert_eq!(view.read(cx).edits, 1));

            cx.simulate_accessibility_activation();
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                let step = nodes.values().find(|n| n["aria"]["role"] == "ListItem").unwrap();
                assert_eq!(step["aria"]["label"], "Access");
                assert_eq!(step["aria"]["position_in_set"], 1);
                assert_eq!(step["aria"]["size_of_set"], 1);
            });
            press(cx, "enter");
            cx.update(|_, cx| assert_eq!(view.read(cx).edits, 2));
        }
    }

    #[test]
    fn resizing_and_changing_axis_keep_keyboard_focus_on_the_same_step() {
        struct Setup {
            axis: Axis,
            size: Size,
            selected: Vec<usize>,
        }

        impl Render for Setup {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Stepper::new("setup")
                    .axis(self.axis)
                    .with_size(self.size)
                    .items(["General", "Access", "Files"].map(|title| StepperItem::new().title(title)))
                    .on_select(cx.listener(|this, index: &usize, _, _| this.selected.push(*index)))
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Setup {
            axis: Axis::Horizontal,
            size: Size::Medium,
            selected: Vec::new(),
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
            w.focus_next(cx);
        });
        for (axis, size) in [
            (Axis::Horizontal, Size::XSmall),
            (Axis::Vertical, Size::Large),
            (Axis::Vertical, px(36.).into()),
            (Axis::Horizontal, Size::Small),
        ] {
            cx.update(|w, cx| {
                view.update(cx, |this, cx| {
                    this.axis = axis;
                    this.size = size;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            press(cx, "enter");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).selected, [1; 4]));
    }

    #[test]
    fn vertical_controls_can_reuse_ids_without_sharing_focus_with_steps_or_each_other() {
        struct Editor(Vec<&'static str>);

        impl Render for Editor {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Stepper::new("editor")
                    .axis(Axis::Vertical)
                    .small()
                    .items(["General", "Access"].map(|title| {
                        StepperItem::new().title(title).child(
                            Pressable::new("header")
                                .accessibility_label("Edit")
                                .child("Edit")
                                .on_click(cx.listener(move |this, _, _, _| this.0.push(title))),
                        )
                    }))
                    .on_select(cx.listener(|this, _, _, _| this.0.push("step")))
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Editor(Vec::new()));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Button").count(), 4);
        });
        for _ in 0..4 {
            cx.update(|w, cx| w.focus_next(cx));
            press(cx, "enter");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).0, ["step", "General", "step", "Access"]));
    }

    #[derive(Default)]
    struct VerticalSteps {
        selected: Vec<usize>,
        invited: usize,
    }

    impl Render for VerticalSteps {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    Stepper::new("history").axis(Axis::Vertical).selected_index(1).items([
                        StepperItem::new().title("Created").description("By Ada"),
                        StepperItem::new()
                            .title("Reviewed")
                            .child(div().size(px(12.)).debug_selector(|| "approvals".into())),
                        StepperItem::new()
                            .title("Released")
                            .error(true)
                            .child(div().size(px(12.)).debug_selector(|| "released".into())),
                    ]),
                )
                .child(
                    Stepper::new("setup")
                        .axis(Axis::Vertical)
                        .small()
                        .items([
                            StepperItem::new().title("Locked").disabled(true),
                            StepperItem::new().title("Access").child(
                                Button::new("invite")
                                    .label("Invite")
                                    .on_click(cx.listener(|this, _, _, _| this.invited += 1)),
                            ),
                        ])
                        .on_select(cx.listener(|this, index: &usize, _, _| this.selected.push(*index))),
                )
        }
    }

    #[test]
    fn a_vertical_stepper_announces_each_step_and_keeps_step_content_independent() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| VerticalSteps::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let list = nodes
                .values()
                .find(|n| n["aria"]["role"] == "List")
                .expect("vertical step list");
            let steps = list["children"].as_array().unwrap();
            assert_eq!(steps.len(), 3);
            for (i, (label, status)) in [
                ("Created", "stepper.completed"),
                ("Reviewed", "stepper.current"),
                ("Released", "stepper.failed"),
            ]
            .into_iter()
            .enumerate()
            {
                let step = &nodes[steps[i].as_str().unwrap()]["aria"];
                assert_eq!(step["role"], "ListItem");
                assert_eq!(step["label"], label);
                assert_eq!(step["position_in_set"], i + 1);
                assert!(step["description"].as_str().unwrap().contains(tr(status)));
            }
        });
        // The content sits below its own step, beside the line and above the next step.
        let content = cx.debug_bounds("approvals").unwrap();
        let next = cx.debug_bounds("released").unwrap();
        assert!(content.left() > px(0.));
        assert!(content.bottom() < next.top());
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "enter");
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).selected, [1]);
            w.focus_next(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).invited, 1);
            assert_eq!(view.read(cx).selected, [1]);
        });
    }
}
