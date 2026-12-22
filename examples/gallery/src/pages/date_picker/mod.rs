pub mod example;

use treen::DatePicker;
use treen::chrono::Duration;
use treen::gpui::*;

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

// Each short snippet can live inside a GPUI render method without a Gallery entity.
macro_rules! picker_code {
    ($id:literal, $initial:literal, $options:literal) => {
        concat!(
            r#"use treen::{DatePicker, DateSelection, chrono};

let today = chrono::Local::now().date_naive();
let selected = window.use_keyed_state("#,
            stringify!($id),
            r#", cx, |_, _| {
    DateSelection::from("#,
            $initial,
            r#")
});
let value = *selected.read(cx);
DatePicker::new("#,
            stringify!($id),
            r#", value)
    .today(today)"#,
            $options,
            r#"
    .on_select(move |date, _, cx| {
        selected.update(cx, |value, cx| {
            *value = *date;
            cx.notify();
        });
    })"#
        )
    };
}

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        DatePicker::new("date", p.examples.dates.usage_picker)
            .today(p.examples.dates.today)
            .on_select(cx.listener(|this, date, _, cx| {
                this.examples.dates.usage_picker = *date;
                cx.notify();
            }))
            .into_any_element()
    },
    |_| picker_code!("date", "today", ""),
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.single_date", render, |_| picker_code!("day", "today", "")),
    variant("examples.date_range", render, |_| {
        picker_code!(
            "range",
            "(today - chrono::Duration::days(6), today)",
            "\n    .max_span_days(31)"
        )
    }),
    variant("examples.quick_choices", render, |_| {
        picker_code!(
            "quick",
            "(today - chrono::Duration::days(6), today)",
            r#"
    .max_date(today)
    .max_span_days(31)
    .preset("今天", (today, today))
    .preset("昨天", (today - chrono::Duration::days(1), today - chrono::Duration::days(1)))
    .preset("近 7 天", (today - chrono::Duration::days(6), today))
    .preset("近 14 天", (today - chrono::Duration::days(13), today))
    .preset("近 30 天", (today - chrono::Duration::days(29), today))"#
        )
    }),
    variant("examples.disabled", render, |_| {
        r#"let today = treen::chrono::Local::now().date_naive();
treen::DatePicker::new("day", today).today(today).disabled(true)"#
    }),
    variant(
        "examples.read_only",
        |p, _| {
            DatePicker::new("locked", p.examples.dates.today)
                .read_only(true)
                .w_full()
                .max_w(px(244.))
                .into_any_element()
        },
        |_| {
            r#"let today = treen::chrono::Local::now().date_naive();
treen::DatePicker::new("locked", today).read_only(true)"#
        },
    ),
    standalone(
        "examples.limited_dates",
        |p, _| super::demo(&p.examples.date_picker_example, example::ReportDates::new),
        |_| include_str!("example.rs"),
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let today = preview.examples.dates.today;
    let mut picker = DatePicker::new(("date-picker", i), preview.examples.dates.pickers[i])
        .today(today)
        .disabled(i == 3)
        .w_full()
        .max_w(px(244.))
        .on_select(cx.listener(move |this, value, _, cx| {
            this.examples.dates.pickers[i] = *value;
            cx.notify();
        }));
    if i == 1 || i == 2 {
        picker = picker.max_span_days(31);
    }
    if i == 2 {
        let yesterday = today - Duration::days(1);
        picker = picker
            .max_date(today)
            .preset(tr("today"), (today, today))
            .preset(tr("yesterday"), (yesterday, yesterday));
        for (key, days) in [("last_7", 7), ("last_14", 14), ("last_30", 30)] {
            picker = picker.preset(tr(key), (today - Duration::days(days - 1), today));
        }
    }
    picker.into_any_element()
}
