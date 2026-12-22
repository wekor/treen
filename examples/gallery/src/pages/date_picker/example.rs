use treen::chrono::{Duration, Local};
use treen::{DatePicker, DateSelection, form_field, prelude::*};

pub struct ReportDates {
    range: DateSelection,
}

impl ReportDates {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        let today = Local::now().date_naive();
        Self {
            range: (today - Duration::days(6), today).into(),
        }
    }
}

impl Render for ReportDates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = Local::now().date_naive();
        let closed = today - Duration::days(14);
        let picker = DatePicker::new("report", self.range)
            .today(today)
            .max_date(today)
            .max_span_days(31)
            .disabled_date(move |date| date == closed)
            .preset("今天", (today, today))
            .preset("近 7 天", (today - Duration::days(6), today))
            .on_select(cx.listener(|view, value, _, cx| {
                view.range = *value;
                cx.notify();
            }));
        form_field("报表日期", picker)
            .description(format!("最多 31 天，不能包含 {closed}"))
            .w_full()
            .max_w(px(300.))
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(ReportDates::new))
            .detach_and_log_err(cx);
    });
}
