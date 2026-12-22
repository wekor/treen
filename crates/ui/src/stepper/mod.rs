//! Ordered steps with a current position and optional descriptions. The compact layout uses numbered
//! markers. The full layout uses icons. Each step delegates activation and focus to Treen's clickable.

use std::{cmp::Ordering, rc::Rc};
use treen_theme::StatusColor;

use crate::{ActiveTheme as _, Icon, Sizable, Size, clickable, tr};
use gpui::prelude::FluentBuilder;
use gpui::*;

type OnSelect = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

const INDICATOR_SIZE: Pixels = px(44.);
const DISK_SIZE: Pixels = px(24.);
const CONNECTOR_INSET: Pixels = px(34.);
const CONNECTOR_THICKNESS: Pixels = px(2.);
// The current step stays highlighted independently of keyboard focus.
const CURRENT_STEP_SPREAD: Pixels = px(4.);

/// An ordered sequence of steps with a controlled current index.
#[derive(IntoElement)]
#[must_use]
pub struct Stepper {
    id: ElementId,
    items: Vec<StepperItem>,
    step: usize,
    size: Size,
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

    /// Set the detail line below the title in the full layout.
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

    fn status(&self, index: usize, current: usize) -> StepStatus {
        if self.error {
            return StepStatus::Failed;
        }
        match index.cmp(&current) {
            Ordering::Less => StepStatus::Completed,
            Ordering::Equal => StepStatus::Current,
            Ordering::Greater => StepStatus::Upcoming,
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepStatus {
    Completed,
    Current,
    Failed,
    Upcoming,
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let accessible = window.is_a11y_active();
        let count = self.items.len();
        let selected = self.step;
        let on_select = self.on_select;
        div()
            .id(self.id)
            .role(if on_select.is_some() { Role::Group } else { Role::List })
            .w_full()
            .flex()
            .children(self.items.into_iter().enumerate().map(|(i, mut item)| {
                let status = item.status(i, selected);
                let last = i + 1 == count;
                let id = ("stepper-step", i);
                let Some(on_select) = on_select.clone() else {
                    item.disabled = true;
                    // Custom children need a stable scope even without an accessibility client.
                    if !accessible && item.children.is_empty() {
                        return draw_step(div(), self.size, i, item, status, last, cx).into_any_element();
                    }
                    let entry = div()
                        .id(id)
                        .role(Role::ListItem)
                        .aria_position_in_set(i + 1)
                        .aria_size_of_set(count)
                        .when(accessible, |entry| item.describe(entry, i, status));
                    return draw_step(entry, self.size, i, item, status, last, cx).into_any_element();
                };
                let button = clickable(id, cx)
                    .disabled(item.disabled)
                    .when(accessible, |button| item.describe(button, i, status))
                    .when(item.disabled, |b| b.cursor_default())
                    .on_click(move |_, window, cx| on_select(&i, window, cx));
                draw_step(button, self.size, i, item, status, last, cx).into_any_element()
            }))
    }
}

fn draw_step<E: Styled + InteractiveElement + ParentElement>(
    base: E,
    size: Size,
    i: usize,
    item: StepperItem,
    status: StepStatus,
    last: bool,
    cx: &App,
) -> E {
    let base = base.relative().flex_1().min_w_0().flex().flex_col().items_center();
    match size {
        Size::XSmall | Size::Small => small_step(base, i, item, status, last, cx),
        _ => step(base, i, item, status, last, cx),
    }
}

// Center the line on the markers and leave the same inset at both ends.
fn connector(marker: Pixels, inset: Pixels, color: Hsla) -> Div {
    div()
        .absolute()
        .top((marker - CONNECTOR_THICKNESS) * 0.5)
        .left(relative(0.5))
        .right(relative(-0.5))
        .mx(inset)
        .h(CONNECTOR_THICKNESS)
        .bg(color)
}

fn step<E: Styled + InteractiveElement + ParentElement>(
    mut button: E,
    i: usize,
    item: StepperItem,
    status: StepStatus,
    last: bool,
    cx: &App,
) -> E {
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
    let indicator = div()
        .size(INDICATOR_SIZE)
        .rounded(t.radius().xl)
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
        .children(item.icon.map(|icon| icon.with_size(Size::Medium)));
    let line = (!last).then(|| {
        let color = if status == StepStatus::Completed {
            t.primary
        } else {
            t.border
        };
        connector(INDICATOR_SIZE, CONNECTOR_INSET, color)
    });
    let mut title = div()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .when(status == StepStatus::Current, |d| d.text_color(t.primary));
    if !item.disabled {
        let group = SharedString::from(format!("stepper-{i}"));
        button = button.group(group.clone());
        title = title.group_hover(group, |s| s.underline());
    }
    button
        .px(t.space().md)
        .text_center()
        .gap(t.space().xs)
        .children(line)
        .child(div().mb(t.space().sm).child(indicator))
        .child(title.child(item.title))
        // Reserve a line for missing descriptions to keep titles aligned.
        .child(
            div()
                .text_sm()
                .text_color(t.muted_foreground)
                .child(item.description.unwrap_or_else(|| "\u{a0}".into())),
        )
}

/// Render a compact marker and connector above the supplied content.
fn small_step<E: Styled + InteractiveElement + ParentElement>(
    button: E,
    i: usize,
    item: StepperItem,
    status: StepStatus,
    last: bool,
    cx: &App,
) -> E {
    let t = cx.theme();
    let hover = t.secondary_hover();
    let disk = div()
        .size(DISK_SIZE)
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
        .when(status == StepStatus::Upcoming && !item.disabled, |d| {
            d.hover(move |d| d.bg(hover))
        })
        .child(match item.icon {
            Some(icon) => icon.small().into_any_element(),
            None => div().child((i + 1).to_string()).into_any_element(),
        });
    let line = (!last).then(|| {
        let color = if status == StepStatus::Completed {
            t.primary
        } else {
            t.muted
        };
        connector(DISK_SIZE, DISK_SIZE * 0.5 + t.space().xs, color)
    });
    button
        .gap(t.space().sm)
        .text_sm()
        .children(line)
        .child(disk)
        .children((item.children.is_empty() && !item.title.is_empty()).then_some(item.title))
        .children(item.children)
}

#[cfg(test)]
mod tests {
    use super::{StepStatus, Stepper, StepperItem};
    use crate::{
        Sizable as _,
        tests::{accessibility_nodes, press, themed_app},
        tr,
    };
    use gpui::{Context, IntoElement, ParentElement, Render, Window, div};

    #[test]
    fn failure_takes_priority_even_when_the_current_index_passes_the_last_step() {
        let step = StepperItem::new();
        assert_eq!(step.status(0, usize::MAX), StepStatus::Completed);
        let failed = step.error(true);
        for current in [0, 1, usize::MAX] {
            assert_eq!(failed.status(1, current), StepStatus::Failed);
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
}
