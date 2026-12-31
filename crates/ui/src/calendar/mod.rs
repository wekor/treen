//! An inline, controlled civil calendar. The owner supplies the value and its notion of today.

use std::rc::Rc;

use chrono::{Datelike, NaiveDate};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
pub use treen_base::calendar::DateSelection;
use treen_base::calendar::{Calendar as Grid, DateLimits, Navigation, OnSelect, View};
use treen_base::{Pressable, table};

use crate::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, focus_ring, focus_visible, tr};

/// A day or inclusive date range. Pass a date for single selection or a pair for range selection.
#[derive(IntoElement)]
#[must_use]
pub struct Calendar {
    id: ElementId,
    pub(super) value: DateSelection,
    pub(super) selected: bool,
    pub(super) limits: DateLimits,
    today: Option<NaiveDate>,
    pub(super) select: Option<OnSelect>,
    pub(super) opening_from: Option<FocusHandle>,
}

impl Calendar {
    /// Create a calendar for the supplied day or range and a stable interaction ID.
    pub fn new(id: impl Into<ElementId>, value: impl Into<DateSelection>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            selected: true,
            limits: DateLimits::default(),
            today: None,
            select: None,
            opening_from: None,
        }
    }

    /// Highlight today without restricting which days can be selected.
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Prevent navigation and selection past the supplied day.
    pub fn max_date(mut self, latest: NaiveDate) -> Self {
        self.limits = self.limits.max_date(latest);
        self
    }

    /// Limit an inclusive range to this many days (minimum one).
    pub fn max_span_days(mut self, days: u32) -> Self {
        self.limits = self.limits.max_span_days(days);
        self
    }

    /// Disable browsing and selection, discarding any unfinished range.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.limits = self.limits.disabled(disabled);
        self
    }

    /// A selected day or range cannot include a date matching this predicate.
    pub fn disabled_date(mut self, disabled: impl Fn(NaiveDate) -> bool + 'static) -> Self {
        self.limits = self.limits.disabled_date(disabled);
        self
    }

    /// Only a complete selection calls this. The next render supplies the accepted value.
    pub fn on_select(mut self, select: impl Fn(&DateSelection, &mut Window, &mut App) + 'static) -> Self {
        self.select = Some(Rc::new(select));
        self
    }
}

const MONTHS: [&str; 12] = [
    "calendar.months.january",
    "calendar.months.february",
    "calendar.months.march",
    "calendar.months.april",
    "calendar.months.may",
    "calendar.months.june",
    "calendar.months.july",
    "calendar.months.august",
    "calendar.months.september",
    "calendar.months.october",
    "calendar.months.november",
    "calendar.months.december",
];

const SHORT_MONTHS: [&str; 12] = [
    "calendar.short_months.january",
    "calendar.short_months.february",
    "calendar.short_months.march",
    "calendar.short_months.april",
    "calendar.short_months.may",
    "calendar.short_months.june",
    "calendar.short_months.july",
    "calendar.short_months.august",
    "calendar.short_months.september",
    "calendar.short_months.october",
    "calendar.short_months.november",
    "calendar.short_months.december",
];

const WEEKDAYS: [&str; 7] = [
    "calendar.weekdays.monday",
    "calendar.weekdays.tuesday",
    "calendar.weekdays.wednesday",
    "calendar.weekdays.thursday",
    "calendar.weekdays.friday",
    "calendar.weekdays.saturday",
    "calendar.weekdays.sunday",
];

fn month(date: NaiveDate) -> &'static str {
    tr(MONTHS[date.month0() as usize])
}

fn header(grid: &Grid, cell: Pixels, window: &mut Window, cx: &mut App) -> Div {
    let date = grid.cursor();
    let active = grid.view();
    let inset = cx.theme().space().s4;
    let hover = cx.theme().accent;
    let muted = cx.theme().muted;
    let mut button = |id: &'static str, action: Navigation, label: SharedString| -> Pressable {
        let mut b = grid.navigation(id, action);
        let focused = !b.is_disabled() && focus_visible(b.focus_handle(window, cx), window);
        b.accessibility_label(label)
            .flex()
            .items_center()
            .justify_center()
            .h(cell)
            .rounded(cx.theme().radius().r6)
            .text_size(Size::Small.control_text_size(cx.theme()))
            .font_weight(FontWeight::MEDIUM)
            .when(focused, |b| b.shadow(focus_ring(cx)))
            .map(|b| {
                if grid.can_navigate(action) {
                    b.cursor_pointer().hover(move |s| s.bg(hover))
                } else {
                    b.opacity(cx.theme().tokens().disabled_opacity)
                }
            })
    };
    let (prev, next) = match active {
        View::Days => ("calendar.prev_month", "calendar.next_month"),
        View::Months => ("calendar.prev_year", "calendar.next_year"),
        View::Years => ("calendar.prev_years", "calendar.next_years"),
    };
    let month = month(date);
    let year: SharedString = date.year().to_string().into();
    div()
        .flex()
        .items_center()
        .child(
            button("previous", Navigation::Previous, tr(prev).into())
                .w(cell)
                .child(Icon::new(IconName::ChevronLeft).with_size(Size::Medium)),
        )
        .child(
            button("month", Navigation::Toggle(View::Months), month.into())
                .ml_auto()
                .px(inset)
                .aria_expanded(active == View::Months)
                .when(active == View::Months, |d| d.bg(muted))
                .child(month),
        )
        .child(
            button("year", Navigation::Toggle(View::Years), year.clone())
                .mr_auto()
                .px(inset)
                .aria_expanded(active == View::Years)
                .when(active == View::Years, |d| d.bg(muted))
                .child(year),
        )
        .child(
            button("next", Navigation::Next, tr(next).into())
                .w(cell)
                .child(Icon::new(IconName::ChevronRight).with_size(Size::Medium)),
        )
}

fn weekdays(cell: Pixels, cx: &App) -> Div {
    div()
        .flex()
        .items_end()
        .h(cell + cx.theme().space().s4)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .children(
            WEEKDAYS
                .into_iter()
                .map(|key| div().w(cell).flex().justify_center().child(tr(key))),
        )
}

const DAYS: [&str; 31] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20",
    "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
];

// The grid already determines the box. Day numbers never wrap or contribute
// to its size, so skip intrinsic text measurement and shape at paint time.
fn day_number(number: &'static str) -> impl Element {
    crate::style::graphic::rectangle(
        size(relative(1.).into(), relative(1.).into()),
        move |bounds, window, cx| {
            if !bounds.intersects(&window.content_mask().bounds) {
                return;
            }
            let style = window.text_style();
            let font_size = style.font_size.to_pixels(window.rem_size());
            let line = window
                .text_system()
                .shape_line(number.into(), font_size, &[style.to_run(number.len())], None);
            // Match GPUI text measurement when centering fractional glyph widths.
            let height = window.pixel_snap(style.line_height.to_pixels(font_size.into(), window.rem_size()));
            let width = line.width.ceil();
            let origin = bounds.center() - point(width * 0.5, height * 0.5);
            let _ = line.paint(
                window.pixel_snap_point(origin),
                height,
                style.text_align,
                Some(width),
                window,
                cx,
            );
        },
    )
}

fn calendar_cell(grid: &Grid, date: NaiveDate, column: usize, today: bool, focused: bool, cx: &App) -> AnyElement {
    let view = grid.view();
    let (start, end) = grid.highlight();
    let band = view == View::Days && grid.has_highlight() && start < end && (start..=end).contains(&date);
    let selected = match view {
        View::Days => grid.has_highlight() && (date == start || date == end),
        View::Months | View::Years => date == grid.cursor(),
    };
    let name = || match view {
        View::Days => date.to_string().into(),
        View::Months => month(date).into(),
        View::Years => date.year().to_string().into(),
    };
    let t = cx.theme();
    let hover = t.accent;
    let draw = |enabled| {
        let slot = || div().flex_1().min_w_0().h_full().when(enabled, |d| d.cursor_pointer());
        // Only a range needs a separate background behind the rounded face.
        let face = if band { div().size_full() } else { slot() };
        let face = face
            .rounded(t.radius().r6)
            .when(selected, |d| d.bg(t.primary).text_color(t.primary_foreground))
            .when(!selected && enabled && !band, |d| d.hover(move |s| s.bg(hover)))
            .when(!enabled, |d| d.opacity(t.tokens().disabled_opacity))
            .when(focused && enabled, |d| d.shadow(focus_ring(cx)));
        let face = match view {
            View::Days => face
                .when(!selected && today && !band, |d| d.bg(t.muted))
                .when(!selected && date.month() != grid.cursor().month(), |d| {
                    d.text_color(t.muted_foreground)
                })
                .child(day_number(DAYS[date.day0() as usize])),
            View::Months => face
                .flex()
                .items_center()
                .justify_center()
                .child(tr(SHORT_MONTHS[date.month0() as usize])),
            View::Years => face.flex().items_center().justify_center().child(name()),
        };
        if !band {
            return face;
        }
        slot()
            .bg(t.muted)
            .when(date == start, |d| d.rounded_l(t.radius().r6))
            .when(date == end, |d| d.rounded_r(t.radius().r6))
            .child(face)
    };
    grid.render_cell(date, column, name, draw)
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let space = cx.theme().space();
        let grid = Grid::mount_with_selection(
            self.id.clone(),
            self.value,
            self.selected,
            self.limits,
            self.select,
            window,
            cx,
        );
        if self.opening_from.is_some_and(|f| f.is_focused(window)) {
            grid.focus_handle().focus(window, cx);
        }
        let cell = Size::Small.control_height(cx.theme());
        let days = grid.view() == View::Days;
        let columns = grid.view().columns();
        let focused = focus_visible(grid.focus_handle(), window);
        let title = format!("{} {}", month(grid.cursor()), grid.cursor().year());
        let mut body = grid
            .grid(title)
            .flex()
            .flex_col()
            .justify_between()
            // The toggle buttons stay under the pointer when switching grids.
            .h(cell * 6. + space.s8 * 5. + if days { px(0.) } else { cell + space.s4 })
            .mt(space.s8)
            .text_size(Size::Small.control_text_size(cx.theme()));
        for row in 0..grid.view().rows() {
            let mut line = table::row(("calendar-row", row), row).flex().h(cell);
            for col in 0..columns {
                let Some(date) = grid.date_at(row * columns + col) else {
                    line = line.child(div().flex_1());
                    continue;
                };
                let active = focused && date == grid.cursor();
                line = line.child(calendar_cell(&grid, date, col, self.today == Some(date), active, cx));
            }
            body = body.child(line);
        }
        div()
            .id(self.id)
            .flex_none()
            .w(cell * 7. + space.s8 * 2.)
            .p(space.s8)
            .flex()
            .flex_col()
            .child(header(&grid, cell, window, cx))
            .when(days, |d| d.child(weekdays(cell, cx)))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::{Calendar, DateSelection, MONTHS, SHORT_MONTHS, WEEKDAYS};
    use crate::tests::{accessibility_nodes, press, themed_app};
    use chrono::NaiveDate;
    use gpui::{Context, IntoElement, Modifiers, Render, Window, point, px};

    #[test]
    fn each_locale_defines_all_calendar_labels() {
        // Read each catalog directly so the English fallback cannot mask a missing key.
        let catalog = crate::_rust_i18n_backend();
        let locales = catalog.available_locales();
        for required in ["en", "zh-CN"] {
            assert!(
                locales.iter().any(|locale| locale == required),
                "missing locale {required}"
            );
        }
        let controls = [
            "calendar.date",
            "calendar.choose_date",
            "calendar.choose_range",
            "calendar.prev_month",
            "calendar.next_month",
            "calendar.prev_year",
            "calendar.next_year",
            "calendar.prev_years",
            "calendar.next_years",
        ];
        for locale in locales {
            for key in controls.into_iter().chain(MONTHS).chain(SHORT_MONTHS).chain(WEEKDAYS) {
                let label = catalog
                    .translate(&locale, key)
                    .unwrap_or_else(|| panic!("missing {locale} {key}"));
                assert_ne!(label, key, "untranslated {locale} {key}");
                assert!(!label.trim().is_empty(), "empty label in {locale} {key}");
                assert_eq!(label, label.trim(), "extra whitespace in {locale} {key}");
            }
        }
    }

    #[test]
    fn labels_follow_the_month_and_weekday_order_of_the_grid() {
        let english = |key| crate::_rust_i18n_backend_translate("en", key).unwrap();
        for (index, key) in MONTHS.into_iter().enumerate() {
            let month = chrono::Month::try_from(index as u8 + 1).unwrap();
            assert_eq!(english(key), month.name());
            assert_eq!(english(SHORT_MONTHS[index]), &month.name()[..3]);
        }
        assert_eq!(WEEKDAYS.map(english), ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]);
    }

    #[derive(Default)]
    struct Form {
        changes: Vec<DateSelection>,
        blocked: Option<NaiveDate>,
        disabled: bool,
    }

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    impl Render for Form {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let end = day(2024, 2, 7);
            let blocked = self.blocked;
            Calendar::new("period", (day(2024, 2, 1), end))
                .max_date(end)
                .disabled(self.disabled)
                .disabled_date(move |date| Some(date) == blocked)
                .on_select(cx.listener(|s, &value, _, _| s.changes.push(value)))
        }
    }

    #[test]
    fn pointer_and_keyboard_share_the_pending_endpoint_and_a_disabled_day_cannot_finish_it() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        // February 2024's second week begins on Monday the fifth.
        for x in [22., 106., 50.] {
            cx.simulate_click(point(px(x), px(126.)), Modifiers::default());
            cx.update(|w, cx| w.draw(cx).clear(cx));
        }
        let first = day(2024, 2, 5);
        let second = day(2024, 2, 6);
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, [DateSelection::Range(first, second)]));
        cx.simulate_click(point(px(22.), px(126.)), Modifiers::default());
        press(cx, "right");
        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).changes,
                [
                    DateSelection::Range(first, second),
                    DateSelection::Range(first, day(2024, 2, 7)),
                ]
            );
        });
    }

    #[test]
    fn disabling_the_pending_start_cancels_only_the_draft_and_keeps_keyboard_focus() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(point(px(22.), px(126.)), Modifiers::default());
        cx.update(|w, cx| {
            let monday = |w: &Window| {
                accessibility_nodes(w)
                    .into_values()
                    .find(|n| n["aria"]["label"] == "2024-02-05")
                    .unwrap()
            };
            w.draw(cx).clear(cx);
            let before = monday(w);
            assert_eq!(before["aria"]["on_action"][0], "Click");
            view.update(cx, |form, cx| {
                form.blocked = Some(day(2024, 2, 5));
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let after = monday(w);
            assert_eq!(before["accesskit_id"], after["accesskit_id"]);
            assert!(after["aria"]["on_action"].is_null());
        });

        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| assert!(view.read(cx).changes.is_empty()));
        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).changes,
                [DateSelection::Range(day(2024, 2, 6), day(2024, 2, 7))]
            );
        });
    }

    #[test]
    fn month_and_year_buttons_browse_without_committing() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        // Move February to January, then 2024 to 2023.
        for x in [83., 125.] {
            cx.simulate_click(point(px(x), px(22.)), Modifiers::default());
            cx.update(|w, cx| w.draw(cx).clear(cx));
            press(cx, "left");
            press(cx, "enter");
        }
        cx.update(|_, cx| assert!(view.read(cx).changes.is_empty()));
        press(cx, "enter");
        press(cx, "enter");
        let expected = day(2023, 1, 1);
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, [DateSelection::Range(expected, expected)]));
    }

    #[test]
    fn day_styling_and_clicks_share_one_eligibility_check_per_cell() {
        use std::{cell::Cell, rc::Rc};

        struct Probe(Rc<Cell<usize>>);
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let calls = self.0.clone();
                Calendar::new("single", day(2024, 2, 7)).disabled_date(move |date| {
                    calls.set(calls.get() + 1);
                    date == day(2024, 2, 8)
                })
            }
        }

        let mut app = themed_app();
        let checks = Rc::new(Cell::new(0));
        let (_, cx) = app.add_window_view(|_, _| Probe(checks.clone()));
        for accessible in [false, true] {
            if accessible {
                cx.simulate_accessibility_activation();
            }
            cx.update(|w, cx| {
                checks.set(0);
                w.refresh();
                w.draw(cx).clear(cx);
                assert_eq!(checks.get(), 42);
            });
        }
    }

    #[test]
    fn late_accessibility_activation_names_all_six_weeks_including_adjacent_months() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Form::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let cells = nodes
                .values()
                .map(|node| &node["aria"])
                .filter(|a| a["role"] == "GridCell")
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), 42);
            for date in day(2024, 1, 29).iter_days().take(42) {
                let name = date.to_string();
                assert!(cells.iter().any(|cell| cell["label"] == name), "{date}");
            }
            assert_eq!(cells.iter().filter(|cell| cell["selected"] == true).count(), 7);
        });
    }

    #[test]
    fn disabling_the_calendar_cancels_the_draft_and_blocks_browsing_and_activation() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let monday = point(px(22.), px(126.));
        let tuesday = point(px(50.), px(126.));
        cx.simulate_click(monday, Modifiers::default());
        cx.update(|w, cx| {
            view.update(cx, |form, cx| {
                form.disabled = true;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(tuesday, Modifiers::default());
        cx.simulate_click(point(px(14.), px(22.)), Modifiers::default());
        press(cx, "pageup");
        press(cx, "enter");
        cx.update(|w, cx| {
            let nodes = accessibility_nodes(w);
            let days = nodes
                .values()
                .map(|n| &n["aria"])
                .filter(|a| a["role"] == "GridCell")
                .collect::<Vec<_>>();
            assert_eq!(days.len(), 42);
            assert!(days.iter().all(|d| d["on_action"].is_null()));
            assert!(days.iter().any(|d| d["label"] == "2024-02-29"));
            assert_eq!(days.iter().filter(|d| d["selected"] == true).count(), 7);
            view.update(cx, |form, cx| {
                assert!(form.changes.is_empty());
                form.disabled = false;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(tuesday, Modifiers::default());
        cx.update(|_, cx| assert!(view.read(cx).changes.is_empty()));
        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).changes,
                [DateSelection::Range(day(2024, 2, 6), day(2024, 2, 7))]
            )
        });
    }

    #[test]
    fn a_day_disabled_mid_click_cannot_start_a_range() {
        for accessible in [false, true] {
            check_interrupted_click(accessible);
        }
    }

    fn check_interrupted_click(accessible: bool) {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Form::default());
        if accessible {
            cx.simulate_accessibility_activation();
        }
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let monday = point(px(22.), px(126.));
        crate::tests::click_across_disable(cx, &view, monday, |form, disabled, _| {
            form.blocked = disabled.then_some(day(2024, 2, 5));
        });
        cx.simulate_click(point(px(50.), px(126.)), Modifiers::default());
        cx.update(|w, cx| {
            assert!(view.read(cx).changes.is_empty());
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(78.), px(126.)), Modifiers::default());
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).changes,
                [DateSelection::Range(day(2024, 2, 6), day(2024, 2, 7))]
            );
        });
    }
}
