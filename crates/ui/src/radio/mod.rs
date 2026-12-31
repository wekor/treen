//! A controlled radio renders either a standard mark and label or a single custom card.

use std::{rc::Rc, time::Duration};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{Pressable, RadioOption};

use crate::ActiveTheme as _;
use crate::field::choice;
use crate::style::{LABEL_MARK_SIZE, LabelMetrics};

/// One choice. Custom children replace the standard mark and visible label.
#[derive(IntoElement)]
#[must_use]
pub struct Radio {
    option: RadioOption,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    tooltip_delay: Option<Duration>,
    children: Vec<AnyElement>,
    ring: Option<fn(&App) -> Vec<BoxShadow>>,
    style: Option<Box<StyleRefinement>>,
}

impl Radio {
    /// Create an unchecked option with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            option: RadioOption {
                id: id.into(),
                checked: false,
                disabled: false,
                on_select: None,
            },
            label: None,
            tooltip: None,
            tooltip_delay: None,
            children: Vec::new(),
            ring: None,
            style: None,
        }
    }

    /// The accessible name, also shown beside the mark for a standard radio.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a hint when the pointer hovers or the control receives keyboard focus.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Override the initial pointer delay for this option.
    pub fn tooltip_show_delay(mut self, delay: Duration) -> Self {
        self.tooltip_delay = Some(delay);
        self
    }

    /// Supply the current selection state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.option.checked = checked;
        self
    }

    /// Prevent this option from being selected.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.option.disabled = disabled;
        self
    }

    /// The keyboard focus ring for a custom card.
    pub fn focus_ring(mut self, ring: fn(&App) -> Vec<BoxShadow>) -> Self {
        self.ring = Some(ring);
        self
    }

    /// A selection request always carries true. The owner stores the selection.
    pub fn on_click(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.option.on_select = Some(Rc::new(f));
        self
    }

    fn draw(self, mut control: Pressable, window: &mut Window, cx: &mut App) -> AnyElement {
        let RadioOption { checked, disabled, .. } = self.option;
        let focus_visible = !disabled && choice::focus_visible(&mut control, window, cx);
        let mut root = control
            .when_some(self.tooltip.clone(), |c, text| {
                let c = c.when_some(self.tooltip_delay, crate::Pressable::tooltip_show_delay);
                crate::tooltip::attach(c, text, window, cx)
            })
            .map(|root| crate::field::feedback(root, crate::field::control_state(false, disabled, false)))
            .when_some(
                self.label
                    .clone()
                    .or_else(crate::field::control_name)
                    .or_else(|| self.tooltip.clone()),
                |r, label| r.accessibility_label(label),
            )
            .when(!disabled && !checked, |r| r.cursor_pointer())
            .when(disabled, |r| {
                r.opacity(cx.theme().tokens().disabled_opacity).cursor_not_allowed()
            });
        if self.children.is_empty() {
            let metrics = LabelMetrics::new(window, cx.theme());
            let mark = radio_mark(checked, focus_visible, cx).my(metrics.mark_margin(LABEL_MARK_SIZE));
            root = choice::row(root, mark, self.label, metrics, cx);
        } else {
            root = root.children(self.children);
        }
        if let Some(style) = self.style {
            root.style().refine(&style);
        }
        if focus_visible && let Some(ring) = self.ring {
            root = root.shadow(ring(cx));
        }
        RenderOnce::render(root, window, cx).into_any_element()
    }
}

impl Styled for Radio {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl ParentElement for Radio {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

impl RenderOnce for Radio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let control = self.option.control();
        self.draw(control, window, cx)
    }
}

type GroupChange = Rc<dyn Fn(&ElementId, &mut Window, &mut App)>;

/// A typed collection keeps selection and traversal in the same order, including grid layouts.
#[derive(IntoElement)]
#[must_use]
pub struct RadioGroup {
    id: ElementId,
    axis: Axis,
    disabled: bool,
    label: Option<SharedString>,
    items: Vec<Radio>,
    selected: Option<ElementId>,
    change: Option<GroupChange>,
    style: StyleRefinement,
}

impl RadioGroup {
    /// Create a group for mutually exclusive options.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Vertical,
            disabled: false,
            label: None,
            items: Vec::new(),
            selected: None,
            change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Set the default flow and accessible orientation. A grid can override the layout.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Disable the entire group. Enabling the group preserves each option's own disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the accessible name of the entire group.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Select by stable option ID, overriding individual checked flags.
    pub fn selected_id(mut self, id: impl Into<ElementId>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Request selection of a different enabled option by ID. A group handler
    /// takes precedence over individual option handlers to avoid double delivery.
    pub fn on_change(mut self, change: impl Fn(&ElementId, &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }

    /// Append a radio option.
    pub fn child(mut self, radio: Radio) -> Self {
        self.items.push(radio);
        self
    }

    /// Append options in display order.
    pub fn children(mut self, items: impl IntoIterator<Item = Radio>) -> Self {
        self.items.extend(items);
        self
    }
}

impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RadioGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        for radio in &mut self.items {
            let option = &mut radio.option;
            option.disabled |= self.disabled;
            if let Some(selected) = &self.selected {
                option.checked = selected == &option.id;
            }
            if !option.disabled
                && let Some(change) = &self.change
            {
                let id = option.id.clone();
                let change = change.clone();
                option.on_select = Some(Rc::new(move |_, window, cx| change(&id, window, cx)));
            }
        }
        let (group, controls) = treen_base::radio_group(self.id, self.axis, &self.items, |r| &r.option, window, cx);
        let mut group = match self.axis {
            Axis::Vertical => group.flex().flex_col(),
            Axis::Horizontal => group
                .flex()
                .when(crate::LayoutDirection::global(cx).is_rtl(), |g| g.flex_row_reverse()),
        };
        group = group.gap(cx.theme().space().s8);
        group.style().refine(&self.style);
        group
            .map(|root| crate::field::feedback(root, crate::field::control_state(false, self.disabled, false)))
            .when_some(self.label.or_else(crate::field::control_name), |g, label| {
                g.aria_label(label)
            })
            .children(self.items.into_iter().zip(controls).map(|(item, control)| {
                // Vertical options keep their full wrapped height. With no shrinking,
                // flex layout can skip a second measurement for the automatic minimum.
                let control = control.when(self.axis == Axis::Vertical && item.children.is_empty(), |row| {
                    row.flex_none().min_h_0()
                });
                item.draw(control, window, cx)
            }))
    }
}

/// The standard radio indicator, including its optional keyboard focus ring.
pub fn radio_mark(checked: bool, focus_visible: bool, cx: &App) -> Div {
    let state = crate::field::control_state(false, false, false);
    let style = choice::mark_style(checked, focus_visible, state, cx);
    div()
        .size(LABEL_MARK_SIZE)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(style.border)
        .bg(style.background)
        .shadow(style.shadow)
        .when(checked, |d| {
            d.child(
                div()
                    .size(cx.theme().space().s8)
                    .rounded_full()
                    .bg(cx.theme().primary_foreground),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::LabelMetrics;
    use crate::{
        ActiveTheme as _, Radio, RadioGroup, focus_ring,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{Axis, Context, IntoElement, Modifiers, ParentElement, Render, Styled, Window, div, point, px};

    #[test]
    fn standard_rows_reserve_a_line_and_respect_explicit_heights() {
        struct Rows;
        impl Render for Rows {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                window.set_rem_size(px(20.));
                let line = LabelMetrics::new(window, cx.theme()).height;
                div()
                    .flex()
                    .items_start()
                    .child(Radio::new("mark"))
                    .child(Radio::new("named").label("Option"))
                    .child(Radio::new("compact").label("Compact").h(px(12.)))
                    .on_children_prepainted(move |bounds, _, _| {
                        assert_eq!(bounds[0].size.height, line);
                        assert_eq!(bounds[1].size.height, line);
                        assert_eq!(bounds[2].size.height, px(12.));
                    })
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Rows);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }

    #[test]
    fn a_short_group_keeps_multiline_labels_inside_their_own_hit_target() {
        struct Choices(Option<gpui::ElementId>);
        impl Render for Choices {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let line = LabelMetrics::new(window, cx.theme()).height;
                RadioGroup::new("choices")
                    .h(line * 2.)
                    .child(Radio::new("first").label("First line\nSecond line\nThird line"))
                    .child(Radio::new("next").label("Next option"))
                    .on_change(cx.listener(|host, id: &gpui::ElementId, _, _| host.0 = Some(id.clone())))
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, _| Choices(None));
        let line = cx.update(|window, cx| LabelMetrics::new(window, cx.theme()).height);
        cx.simulate_click(point(px(8.), line * 1.5), Modifiers::default());
        cx.update(|_, cx| assert_eq!(host.read(cx).0, Some("first".into())));
    }

    #[derive(Default)]
    struct Form {
        card: bool,
        changes: usize,
    }

    impl Render for Form {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let choice = |name: &'static str, card| {
                Radio::new(name)
                    .label(name)
                    .checked(card == self.card)
                    .size(px(100.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.card = card;
                        this.changes += 1;
                        cx.notify();
                    }))
            };
            RadioGroup::new("mode")
                .axis(Axis::Horizontal)
                .accessibility_label("Mode")
                .child(choice("Standard", false))
                .child(choice("Card", true).focus_ring(focus_ring).child(div().size_full()))
        }
    }

    #[test]
    fn group_change_uses_the_option_id_and_suppresses_duplicate_delivery() {
        struct Choices(Vec<gpui::ElementId>);
        impl Render for Choices {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                RadioGroup::new("choices")
                    .accessibility_label("Choices")
                    .selected_id(self.0.last().cloned().unwrap_or_else(|| "first".into()))
                    .child(Radio::new("first").label("One"))
                    .child(Radio::new("skip").label("Two").disabled(true))
                    .child(
                        Radio::new("last")
                            .label("Three")
                            .checked(true)
                            .on_click(|_, _, _| panic!("group must handle selection")),
                    )
                    .on_change(cx.listener(|host, id: &gpui::ElementId, _, cx| {
                        host.0.push(id.clone());
                        cx.notify();
                    }))
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, _| Choices(Vec::new()));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
        });
        for key in ["space", "down", "space", "up"] {
            press(cx, key);
        }
        cx.update(|_, cx| assert_eq!(host.read(cx).0, [gpui::ElementId::from("last"), "first".into()]));
    }

    #[test]
    fn disabling_the_group_blocks_all_options_and_preserves_individual_limits() {
        struct Options {
            disabled: bool,
            changes: usize,
        }
        impl Render for Options {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                RadioGroup::new("options")
                    .disabled(self.disabled)
                    .selected_id("one")
                    .child(Radio::new("one").label("One").h(px(30.)))
                    .child(Radio::new("two").label("Two").h(px(30.)).disabled(true))
                    .child(Radio::new("three").label("Three").h(px(30.)))
                    .on_change(cx.listener(|host, id: &gpui::ElementId, _, _| {
                        assert_eq!(id, &gpui::ElementId::from("three"));
                        host.changes += 1;
                    }))
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, _| Options {
            disabled: true,
            changes: 0,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let radios = nodes
                .values()
                .map(|node| &node["aria"])
                .filter(|a| a["role"] == "RadioButton")
                .collect::<Vec<_>>();
            assert_eq!(radios.len(), 3);
            for radio in radios {
                assert_eq!(radio["selected"], radio["label"] == "One");
                assert!(
                    !radio["on_action"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|s| s == "Click"))
                );
            }
        });
        cx.simulate_click(point(px(10.), px(75.)), Modifiers::default());
        cx.update(|w, cx| {
            assert_eq!(host.read(cx).changes, 0);
            host.update(cx, |host, cx| {
                host.disabled = false;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for node in nodes
                .values()
                .map(|n| &n["aria"])
                .filter(|a| a["role"] == "RadioButton")
            {
                let clickable = node["on_action"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|s| s == "Click"));
                assert_eq!(clickable, node["label"] != "Two");
            }
            w.focus_next(cx);
        });
        press(cx, "down");
        cx.update(|_, cx| assert_eq!(host.read(cx).changes, 1));
    }

    #[test]
    fn rtl_horizontal_radios_reverse_left_and_right_but_keep_up_and_down() {
        struct Row(Vec<gpui::ElementId>);
        impl Render for Row {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                RadioGroup::new("row")
                    .axis(Axis::Horizontal)
                    .selected_id(self.0.last().cloned().unwrap_or_else(|| "one".into()))
                    .children(["one", "two", "three"].map(|id| Radio::new(id).label(id)))
                    .on_change(cx.listener(|host, id: &gpui::ElementId, _, cx| {
                        host.0.push(id.clone());
                        cx.notify();
                    }))
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, _| Row(Vec::new()));
        cx.update(|w, cx| {
            crate::LayoutDirection::Rtl.set_global(cx);
            w.draw(cx).clear(cx);
            w.focus_next(cx);
        });
        for key in ["left", "down", "right", "up"] {
            press(cx, key);
        }
        cx.update(|_, cx| {
            assert_eq!(
                host.read(cx).0,
                ["two", "three", "two", "one"].map(gpui::ElementId::from)
            )
        });
    }

    #[test]
    fn a_whole_card_is_one_named_choice_in_the_same_keyboard_group() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(point(px(185.), px(85.)), Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(view.read(cx).card);
            let nodes = accessibility_nodes(w);
            let choices = nodes
                .values()
                .map(|n| &n["aria"])
                .filter(|a| a["role"] == "RadioButton")
                .collect::<Vec<_>>();
            assert_eq!(choices.len(), 2);
            assert!(choices.iter().any(|r| r["label"] == "Card" && r["selected"] == true));
        });
        press(cx, "left");
        press(cx, "space");
        cx.update(|_, cx| {
            assert!(!view.read(cx).card);
            assert_eq!(view.read(cx).changes, 2);
        });
    }
}
