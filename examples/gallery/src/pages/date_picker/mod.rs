pub mod example;

use treen::chrono::Duration;
use treen::gpui::*;
use treen::{DatePicker, DateSelection};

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
        DatePicker::range("period", p.examples.dates.usage_picker, p.examples.dates.today)
            .on_select(cx.listener(|this, date: &DateSelection, _, cx| {
                this.examples.dates.usage_picker = Some(date.bounds());
                cx.notify();
            }))
            .on_clear(cx.listener(|this, _, _, cx| {
                this.examples.dates.usage_picker = None;
                cx.notify();
            }))
            .into_any_element()
    },
    |_| {
        r#"use treen::{DatePicker, chrono};

let today = chrono::Local::now().date_naive();
let selected = window.use_keyed_state("period", cx, |_, _| None);
let clear = selected.clone();
DatePicker::range("period", *selected.read(cx), today)
    .on_select(move |date, _, cx| {
        selected.update(cx, |value, cx| {
            *value = Some(date.bounds());
            cx.notify();
        });
    })
    .on_clear(move |_, _, cx| clear.write(cx, None))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.single_date", render, |_| {
        r#"use treen::{DatePicker, chrono};

let today = chrono::Local::now().date_naive();
let selected = window.use_keyed_state("day", cx, |_, _| None);
let clear = selected.clone();
DatePicker::single("day", *selected.read(cx), today)
    .accessibility_label("交付日期")
    .placeholder("选择交付日期")
    .on_select(move |date, _, cx| {
        selected.update(cx, |value, cx| {
            *value = Some(date.bounds().0);
            cx.notify();
        });
    })
    .on_clear(move |_, _, cx| clear.write(cx, None))"#
    }),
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
    let id = ("date-picker", i);
    let value = preview.examples.dates.pickers[i].map(DateSelection::bounds);
    let mut picker = match i {
        1 | 2 => DatePicker::range(id, value, today).max_span_days(31),
        _ => DatePicker::single(id, value.map(|(day, _)| day), today),
    }
    .disabled(i == 3)
    .w_full()
    .max_w(px(244.))
    .on_select(cx.listener(move |this, value, _, cx| {
        this.examples.dates.pickers[i] = Some(*value);
        cx.notify();
    }));
    if i == 0 {
        picker = picker
            .accessibility_label(tr("delivery_date"))
            .placeholder(tr("choose_delivery_date"))
            .on_clear(cx.listener(move |this, _, _, cx| {
                this.examples.dates.pickers[i] = None;
                cx.notify();
            }));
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
