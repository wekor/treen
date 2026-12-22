use treen::Calendar;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, _| Calendar::new("example", p.examples.dates.today).into_any_element(),
    |_| {
        r#"use treen::Calendar;

let today = treen::chrono::Local::now().date_naive();
Calendar::new("example", today)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.single_date", render, |_| {
        r#"let today = treen::chrono::Local::now().date_naive();
Calendar::new("date", today).today(today)"#
    }),
    variant("examples.date_range_through_today", render, |_| {
        r#"let today = treen::chrono::Local::now().date_naive();
let start = today - treen::chrono::Duration::days(6);
Calendar::new("range", (start, today))
    .today(today)
    .max_date(today)"#
    }),
    variant(
        "examples.disabled",
        |p, _| {
            Calendar::new("locked", p.examples.dates.today)
                .disabled(true)
                .into_any_element()
        },
        |_| {
            r#"let today = treen::chrono::Local::now().date_naive();
treen::Calendar::new("locked", today).disabled(true)"#
        },
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    if preview.compact {
        use treen::chrono::{Datelike as _, Duration};
        use treen::theme::ActiveTheme as _;
        let today = preview.examples.dates.today;
        let t = cx.theme();
        return div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(today.format("%Y / %m").to_string()),
            )
            .child(div().flex().children((-3..=3).map(|offset| {
                let day = today + Duration::days(offset);
                let cell = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded_md()
                    .text_sm()
                    .child(day.day().to_string());
                if day == today {
                    cell.bg(t.primary).text_color(t.primary_foreground)
                } else {
                    cell
                }
            })))
            .into_any_element();
    }
    let i = preview.index;
    let mut calendar = Calendar::new(("calendar", i), preview.examples.dates.calendars[i])
        .today(preview.examples.dates.today)
        .on_select(cx.listener(move |this, value, _, cx| {
            this.examples.dates.calendars[i] = *value;
            cx.notify();
        }));
    if i == 1 {
        calendar = calendar.max_date(preview.examples.dates.today);
    }
    calendar.into_any_element()
}
