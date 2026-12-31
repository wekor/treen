//! A controlled date field with one inline calendar and optional quick choices.

use chrono::NaiveDate;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::date_picker::DatePicker as Picker;

use crate::{
    ActiveTheme as _, Button, ButtonVariants as _, Calendar, DateSelection, Icon, IconName, Sizable as _, Size,
    overlay::popup, tr,
};

type OnClear = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A single-day or inclusive-range picker. Keep the accepted value with the surrounding form.
#[derive(IntoElement)]
#[must_use]
pub struct DatePicker {
    id: ElementId,
    calendar: Calendar,
    presets: Vec<(SharedString, DateSelection)>,
    label: Option<SharedString>,
    name: Option<SharedString>,
    clear: Option<OnClear>,
    disabled: bool,
    read_only: bool,
    style: StyleRefinement,
}

impl DatePicker {
    /// Pass a date for single selection or a pair for range selection.
    pub fn new(id: impl Into<ElementId>, value: impl Into<DateSelection>) -> Self {
        Self {
            id: id.into(),
            calendar: Calendar::new("picker-calendar", value),
            presets: Vec::new(),
            label: None,
            name: None,
            clear: None,
            disabled: false,
            read_only: false,
            style: StyleRefinement::default(),
        }
    }

    /// A single date that can be empty. Pass `None` to show the placeholder and
    /// open the calendar at the host's notion of today without selecting it.
    pub fn single(id: impl Into<ElementId>, value: Option<NaiveDate>, today: NaiveDate) -> Self {
        let mut picker = Self::new(id, value.unwrap_or(today)).today(today);
        picker.calendar.selected = value.is_some();
        picker
    }

    /// An inclusive range that can be empty. The placeholder remains visible
    /// until the host accepts both endpoints.
    pub fn range(id: impl Into<ElementId>, value: Option<(NaiveDate, NaiveDate)>, today: NaiveDate) -> Self {
        let mut picker = Self::new(id, value.unwrap_or((today, today))).today(today);
        picker.calendar.selected = value.is_some();
        picker
    }

    /// Override the localized hint shown only while no date or range is selected.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        if !self.calendar.selected {
            self.label = Some(text.into());
        }
        self
    }

    /// Override the formatted field value without changing the selection or accessible name.
    pub fn display_value(mut self, label: impl Into<SharedString>) -> Self {
        if self.calendar.selected {
            self.label = Some(label.into());
        }
        self
    }

    /// Offer a clear button for an editable selection. Set the owner's value to `None`
    /// in this callback to accept the request. Clearing never calls [Self::on_select].
    pub fn on_clear(mut self, clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        if self.calendar.selected {
            self.clear = Some(Box::new(clear));
        }
        self
    }

    /// Set the accessible name of the date trigger.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Disable the trigger and prevent date selection.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keep the displayed value focusable while preventing the calendar from opening.
    /// Switching to read-only discards an unfinished selection without calling `on_select`.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Highlight this date using the caller's time zone.
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.calendar = self.calendar.today(today);
        self
    }

    /// Inclusive upper bound for the calendar and quick choices.
    pub fn max_date(mut self, latest: NaiveDate) -> Self {
        self.calendar = self.calendar.max_date(latest);
        self
    }

    /// Limit an inclusive range to this many days (minimum one), including quick choices.
    pub fn max_span_days(mut self, days: u32) -> Self {
        self.calendar = self.calendar.max_span_days(days);
        self
    }

    /// Exclude matching days, also inside ranges and quick choices.
    pub fn disabled_date(mut self, disabled: impl Fn(NaiveDate) -> bool + 'static) -> Self {
        self.calendar = self.calendar.disabled_date(disabled);
        self
    }

    /// Add a quick choice of the same kind as the field.
    pub fn preset(mut self, label: impl Into<SharedString>, value: impl Into<DateSelection>) -> Self {
        self.presets.push((label.into(), value.into()));
        self
    }

    /// The callback runs after closing the picker. Ignoring a choice preserves the previous value.
    pub fn on_select(mut self, select: impl Fn(&DateSelection, &mut Window, &mut App) + 'static) -> Self {
        self.calendar = self.calendar.on_select(select);
        self
    }
}

impl Styled for DatePicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let space = cx.theme().space();
        let options = crate::field::control_state(false, self.disabled, self.read_only);
        let picker = Picker::mount(self.id.clone(), options, window, cx);
        if !self.disabled {
            crate::field::register_focus(&picker.focus_handle(cx));
        }
        let mut calendar = self.calendar;
        let selected = calendar.selected;
        let label = self.label.unwrap_or_else(|| {
            if !selected {
                return tr(match calendar.value {
                    DateSelection::Day(_) => "calendar.choose_date",
                    DateSelection::Range(..) => "calendar.choose_range",
                })
                .into();
            }
            let (start, end) = calendar.value.bounds();
            if start == end {
                start.to_string()
            } else {
                format!("{start} - {end}")
            }
            .into()
        });
        let name = self
            .name
            .or_else(crate::field::control_name)
            .unwrap_or_else(|| tr("calendar.date").into());
        let muted = cx.theme().muted_foreground;
        let height = Size::Medium.control_height(cx.theme());
        let clear = self.clear.filter(|_| !self.disabled && !self.read_only);
        let field = crate::field::picker_with_state("field", Size::Medium, picker.focused(window, cx), options, cx)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!selected, |d| d.text_color(muted))
                    .child(label.clone()),
            );
        let field = if clear.is_some() {
            field.pr(height)
        } else {
            field.child(Icon::new(IconName::Calendar).with_size(Size::Medium).text_color(muted))
        };
        let trigger = picker
            .trigger(cx)
            .map(|root| crate::field::feedback(root, options))
            .aria_label(name.clone())
            .map(|d| {
                if selected {
                    d.aria_value(label)
                } else {
                    d.aria_placeholder(label)
                }
            })
            .w_full()
            .rounded(Size::Medium.control_radius(cx.theme()))
            .bg(cx.theme().background)
            .child(field);
        let clear = clear.map(|on_clear| {
            let foreground = cx.theme().foreground;
            picker
                .clear_button(on_clear)
                .accessibility_label(tr("common.clear_text"))
                .absolute()
                .top_0()
                .right_0()
                .size(height)
                .flex()
                .items_center()
                .justify_center()
                .rounded(Size::Medium.control_radius(cx.theme()))
                .cursor_pointer()
                .text_color(muted)
                .hover(move |s| s.text_color(foreground))
                .focus_visible(|s| s.shadow(crate::focus_ring(cx)))
                .child(Icon::new(IconName::CircleX).with_size(Size::Medium))
        });
        let mut host = picker
            .host_with_panel(self.id, cx, move |picker, bounds, panel, window, cx| {
                let select = picker.selection(calendar.select.take());
                let mut panel = popup::surface(panel.shadow_md(), cx).aria_label(name).flex();
                if !self.presets.is_empty() {
                    let buttons = self.presets.into_iter().enumerate().map(|(i, (label, value))| {
                        let select = select.clone();
                        let allowed = calendar.limits.allows_preset(calendar.value, value);
                        Button::new(("preset", i))
                            .ghost()
                            .small()
                            .w_full()
                            .justify_start()
                            .label(label)
                            .disabled(!allowed)
                            .on_click(move |_, w, cx| select(&value, w, cx))
                    });
                    panel = panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(space.s2)
                            .p(space.s8)
                            .border_r_1()
                            .border_color(cx.theme().border)
                            .children(buttons),
                    );
                }
                calendar.opening_from = Some(picker.panel_focus(cx));
                calendar.select = Some(select);
                panel = panel.child(calendar);
                let duration = cx.theme().motion_tokens().duration_popup;
                popup::show_picker(bounds, panel, "date-in", duration, window, cx);
            })
            .relative()
            .w_full()
            .child(treen_base::control_root(trigger, self.disabled))
            .children(clear);
        host.style().refine(&self.style);
        host
    }
}

#[cfg(test)]
mod tests {
    use super::{DatePicker, DateSelection};
    use crate::tests::{accessibility_nodes, press, themed_app};
    use chrono::NaiveDate;
    use gpui::{Context, IntoElement, Modifiers, Render, Styled as _, VisualTestContext, Window, point, px};
    use serde_json::Value;

    #[derive(Default)]
    struct Field {
        changes: Vec<DateSelection>,
        disabled: bool,
        read_only: bool,
        value: Option<DateSelection>,
    }

    fn day(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2024, month, day).unwrap()
    }

    impl Render for Field {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            DatePicker::new("date", self.value.unwrap_or_else(|| (day(2, 27), day(2, 29)).into()))
                .read_only(self.read_only)
                .accessibility_label("Dates")
                .max_date(day(3, 3))
                .disabled(self.disabled)
                .w(px(240.))
                .on_select(cx.listener(|s, &selection, _, _| s.changes.push(selection)))
        }
    }

    fn nodes(cx: &mut VisualTestContext) -> Vec<Value> {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            accessibility_nodes(w)
                .into_values()
                .map(|mut n| n["aria"].take())
                .collect()
        })
    }

    fn trigger(nodes: &[Value]) -> &Value {
        nodes.iter().find(|n| n["role"] == "ComboBox").unwrap()
    }

    fn selected_days(nodes: &[Value]) -> usize {
        nodes
            .iter()
            .filter(|n| n["role"] == "GridCell" && n["selected"] == true)
            .count()
    }

    #[test]
    fn placeholder_is_independent_of_name_value_and_focus_and_returns_on_clear() {
        #[derive(Default)]
        struct Delivery {
            date: Option<NaiveDate>,
            changes: usize,
            read_only: bool,
            disabled: bool,
        }
        impl Render for Delivery {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                DatePicker::single("delivery", self.date, day(2, 29))
                    .accessibility_label("Delivery")
                    .placeholder("Choose a day")
                    .display_value("Leap day")
                    .read_only(self.read_only)
                    .disabled(self.disabled)
                    .w(px(240.))
                    .on_select(cx.listener(|s, date: &DateSelection, _, cx| {
                        s.date = Some(date.bounds().0);
                        s.changes += 1;
                        cx.notify();
                    }))
                    .on_clear(cx.listener(|s, _, _, cx| {
                        s.date = None;
                        cx.notify();
                    }))
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Delivery::default());
        cx.simulate_accessibility_activation();
        let empty = nodes(cx);
        assert_eq!(trigger(&empty)["label"], "Delivery");
        assert_eq!(trigger(&empty)["placeholder"], "Choose a day");
        assert!(trigger(&empty)["value"].is_null());
        assert!(!empty.iter().any(|n| n["role"] == "Button"));
        cx.simulate_click(point(px(60.), px(16.)), Modifiers::default());
        let open = nodes(cx);
        assert_eq!(selected_days(&open), 0);
        assert_eq!(trigger(&open)["placeholder"], "Choose a day");
        press(cx, "enter");
        let filled = nodes(cx);
        assert_eq!(trigger(&filled)["value"], "Leap day");
        assert!(trigger(&filled)["placeholder"].is_null());
        assert!(filled.iter().any(|n| n["label"] == crate::tr("common.clear_text")));
        cx.update(|_, cx| assert_eq!(view.read(cx).date, Some(day(2, 29))));
        for (read_only, disabled) in [(true, false), (false, true), (false, false)] {
            cx.update(|_, cx| {
                view.update(cx, |s, cx| {
                    s.read_only = read_only;
                    s.disabled = disabled;
                    cx.notify();
                })
            });
            let tree = nodes(cx);
            assert_eq!(tree.iter().any(|n| n["role"] == "Button"), !read_only && !disabled);
        }
        cx.simulate_click(point(px(60.), px(16.)), Modifiers::default());
        assert_eq!(selected_days(&nodes(cx)), 1);
        press(cx, "escape");
        let focus = cx.update(|w, cx| w.focused(cx).unwrap());
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "space");
        let cleared = nodes(cx);
        assert_eq!(trigger(&cleared)["placeholder"], "Choose a day");
        assert_eq!(trigger(&cleared)["expanded"], false);
        cx.update(|w, cx| {
            assert!(focus.is_focused(w));
            assert_eq!(view.read(cx).changes, 1);
            assert_eq!(view.read(cx).date, None);
        });
    }

    #[test]
    fn an_empty_range_keeps_its_hint_until_both_endpoints_are_accepted() {
        #[derive(Default)]
        struct Period(Option<(NaiveDate, NaiveDate)>);
        impl Render for Period {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                DatePicker::range("period", self.0, day(3, 3))
                    .max_date(day(3, 1))
                    .preset("Wrong mode", day(2, 29))
                    .preset("Two days", (day(2, 29), day(3, 1)))
                    .w(px(240.))
                    .on_select(cx.listener(|s, date: &DateSelection, _, cx| {
                        s.0 = Some(date.bounds());
                        cx.notify();
                    }))
                    .on_clear(cx.listener(|s, _, _, cx| {
                        s.0 = None;
                        cx.notify();
                    }))
            }
        }
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Period::default());
        cx.simulate_accessibility_activation();
        let hint = crate::tr("calendar.choose_range");
        assert_eq!(trigger(&nodes(cx))["placeholder"], hint);
        cx.simulate_click(point(px(60.), px(16.)), Modifiers::default());
        let open = nodes(cx);
        assert_eq!(selected_days(&open), 0);
        assert!(
            open.iter()
                .any(|n| n["label"] == "Wrong mode" && n["on_action"].is_null())
        );
        assert!(
            open.iter()
                .any(|n| n["label"] == "Two days" && !n["on_action"].is_null())
        );
        press(cx, "left");
        press(cx, "enter");
        let draft = nodes(cx);
        assert_eq!(trigger(&draft)["placeholder"], hint);
        assert!(trigger(&draft)["value"].is_null());
        assert_eq!(selected_days(&draft), 1);
        press(cx, "escape");
        press(cx, "enter");
        assert_eq!(selected_days(&nodes(cx)), 0);
        for key in ["left", "enter", "right", "enter"] {
            press(cx, key);
        }
        assert_eq!(trigger(&nodes(cx))["value"], "2024-02-29 - 2024-03-01");
        press(cx, "enter");
        press(cx, "space");
        cx.simulate_click(point(px(224.), px(16.)), Modifiers::default());
        let cleared = nodes(cx);
        assert_eq!(trigger(&cleared)["expanded"], false);
        assert_eq!(trigger(&cleared)["placeholder"], hint);
        cx.update(|_, cx| assert!(view.read(cx).0.is_none()));
    }

    #[test]
    fn read_only_closes_the_panel_without_committing_and_still_accepts_owner_updates() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Field::default());
        cx.simulate_accessibility_activation();
        let field = point(px(60.), px(16.));
        nodes(cx);
        crate::tests::click_across_disable(cx, &view, field, |host, locked, _| host.read_only = locked);
        assert!(!nodes(cx).iter().any(|a| a["role"] == "Grid"));
        cx.simulate_click(field, Modifiers::default());
        assert!(nodes(cx).iter().any(|a| a["role"] == "Grid"));
        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| {
            view.update(cx, |host, cx| {
                host.read_only = true;
                host.value = Some((day(3, 1), day(3, 3)).into());
                cx.notify();
            })
        });
        let locked = nodes(cx);
        let trigger = trigger(&locked);
        assert_eq!(trigger["value"], "2024-03-01 - 2024-03-03");
        assert_eq!(trigger["expanded"], false);
        assert_eq!(trigger["on_action"], serde_json::json!(["Focus"]));
        assert!(!locked.iter().any(|n| n["role"] == "Grid"));
        cx.simulate_click(field, Modifiers::default());
        let focus = cx.update(|w, cx| w.focused(cx).unwrap());
        for key in ["down", "enter", "space"] {
            press(cx, key);
            assert!(!nodes(cx).iter().any(|n| n["role"] == "Grid"));
        }
        cx.update(|w, cx| {
            assert!(focus.is_focused(w));
            view.update(cx, |host, cx| {
                assert!(host.changes.is_empty());
                host.read_only = false;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        press(cx, "enter");
        assert!(nodes(cx).iter().any(|n| n["role"] == "Grid"));
    }

    #[test]
    fn disabling_the_trigger_cancels_an_unfinished_click() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Field::default());
        cx.simulate_accessibility_activation();
        let field = point(px(60.), px(16.));
        nodes(cx);
        crate::tests::click_across_disable(cx, &view, field, |host, disabled, _| host.disabled = disabled);
        assert!(!nodes(cx).iter().any(|a| a["role"] == "Grid"));
        cx.simulate_click(field, Modifiers::default());
        assert!(nodes(cx).iter().any(|a| a["role"] == "Grid"));
    }

    #[test]
    fn popup_exposes_one_grid_and_disabling_the_open_picker_cancels_its_draft() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Field::default());
        cx.simulate_accessibility_activation();
        let closed = nodes(cx);
        let trigger = trigger(&closed);
        assert_eq!(trigger["label"], "Dates");
        assert_eq!(trigger["expanded"], false);
        let field = point(px(60.), px(16.));
        cx.simulate_click(field, Modifiers::default());
        let open = nodes(cx);
        assert_eq!(open.iter().filter(|a| a["role"] == "Dialog").count(), 1);
        assert_eq!(open.iter().filter(|a| a["role"] == "Grid").count(), 1);
        let days: Vec<_> = open.iter().filter(|a| a["role"] == "GridCell").collect();
        assert_eq!(days.len(), 42);
        assert_eq!(days.iter().filter(|d| d["selected"] == true).count(), 3);
        assert!(days.iter().any(|d| d["label"] == "2024-02-29" && d["selected"] == true));
        assert!(
            days.iter()
                .any(|d| d["label"] == "2024-03-04" && d["on_action"].is_null())
        );
        press(cx, "right");
        press(cx, "enter");
        assert_eq!(selected_days(&nodes(cx)), 1);
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                s.disabled = true;
                cx.notify();
            })
        });
        assert!(!nodes(cx).iter().any(|a| a["role"] == "Grid"));
        cx.simulate_click(field, Modifiers::default());
        assert!(!nodes(cx).iter().any(|a| a["role"] == "Grid"));
        cx.update(|_, cx| assert!(view.read(cx).changes.is_empty()));
    }

    #[test]
    fn paging_does_not_commit_and_outside_press_discards_the_pending_endpoint() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Field::default());
        cx.simulate_accessibility_activation();
        let field = point(px(60.), px(16.));
        nodes(cx);
        cx.simulate_click(field, Modifiers::default());
        nodes(cx);
        press(cx, "pageup");
        press(cx, "enter");
        cx.simulate_click(point(px(520.), px(310.)), Modifiers::default());
        assert!(!nodes(cx).iter().any(|a| a["role"] == "Grid"));
        cx.simulate_click(field, Modifiers::default());
        nodes(cx);
        press(cx, "home");
        press(cx, "space");
        press(cx, "end");
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).changes, [DateSelection::Range(day(2, 26), day(3, 3))]);
        });
        cx.simulate_click(field, Modifiers::default());
        let reopened = nodes(cx);
        assert!(
            reopened
                .iter()
                .any(|d| d["label"] == "2024-02-27" && d["selected"] == true)
        );
        assert!(
            reopened
                .iter()
                .any(|d| d["label"] == "2024-02-26" && d["selected"] == false)
        );
    }

    #[test]
    fn presets_and_keyboard_cannot_bypass_range_or_day_limits() {
        struct Limited(Vec<DateSelection>);
        impl Render for Limited {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                DatePicker::new("limited", (day(2, 1), day(2, 2)))
                    .max_span_days(3)
                    .disabled_date(|date| date == day(2, 5))
                    .preset("Too long", (day(2, 1), day(2, 4)))
                    .preset("Blocked", (day(2, 4), day(2, 6)))
                    .preset("Valid", (day(2, 1), day(2, 3)))
                    .on_select(cx.listener(|s, &value, _, _| s.0.push(value)))
            }
        }
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Limited(Vec::new()));
        cx.simulate_accessibility_activation();
        nodes(cx);
        cx.simulate_click(point(px(60.), px(16.)), Modifiers::default());
        let open = nodes(cx);
        for name in ["Too long", "Blocked"] {
            assert!(open.iter().any(|a| a["label"] == name && a["on_action"].is_null()));
        }
        press(cx, "enter");
        for _ in 0..3 {
            press(cx, "right");
        }
        press(cx, "enter");
        cx.update(|_, cx| assert!(view.read(cx).0.is_empty()));
        assert!(nodes(cx).iter().any(|n| n["role"] == "Grid"));
        press(cx, "left");
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, [(day(2, 1), day(2, 3)).into()]));
    }
}
