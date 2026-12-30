//! Keep one chart view per panel and replace just the data that changed.

use treen::{Button, ChartView, LineChart, SegmentedBar, prelude::*};

const DESKTOP: [u32; 6] = [186, 305, 237, 73, 209, 214];
const UPDATED: [u32; 6] = [143, 224, 175, 310, 253, 362];
const MOBILE: [u32; 6] = [80, 200, 120, 190, 130, 140];

pub struct Dashboard {
    desktop: ChartView<[u32; 6]>,
    mobile: ChartView<[u32; 6]>,
    updated: bool,
    month: Option<usize>,
}

fn panel(names: (&'static str, &'static str), values: [u32; 6], cx: &mut Context<Dashboard>) -> ChartView<[u32; 6]> {
    let dashboard = cx.weak_entity();
    ChartView::new(
        values,
        move |values, _| {
            let name = if &*treen::rust_i18n::locale() == "zh-CN" {
                names.0
            } else {
                names.1
            };
            let dashboard = dashboard.clone();
            LineChart::new("visits", values.iter().enumerate())
                .accessibility_label(name)
                .label(|(month, _)| format!("{:02}", month + 1))
                .series(name, |(_, visits)| **visits)
                .x_tick_count(2)
                .animate_changes(true)
                .on_activate(move |row, _, cx| {
                    let _ = dashboard.update(cx, |this, cx| {
                        this.month = Some(row.index);
                        cx.notify();
                    });
                })
                .legend(true)
                .size_full()
                .into_any_element()
        },
        cx,
    )
    .flex_1()
    .min_w_0()
    .h(px(180.))
}

impl Dashboard {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            desktop: panel(("桌面端", "Desktop"), DESKTOP, cx),
            mobile: panel(("移动端", "Mobile"), MOBILE, cx),
            updated: false,
            month: None,
        }
    }
}

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chinese = &*treen::rust_i18n::locale() == "zh-CN";
        let action = if chinese {
            "更新桌面端数据"
        } else {
            "Update desktop visits"
        };
        div()
            .w_full()
            .max_w(px(690.))
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap_4()
                    .child(self.desktop.clone())
                    .child(self.mobile.clone()),
            )
            .children(self.month.map(|index| {
                let month = index + 1;
                let desktop = if self.updated { UPDATED[index] } else { DESKTOP[index] };
                let mobile = MOBILE[index];
                let text = if chinese {
                    format!("{month} 月 · 桌面端 {desktop} · 移动端 {mobile}")
                } else {
                    format!("Month {month} · Desktop {desktop} · Mobile {mobile}")
                };
                div().w_full().flex().flex_col().gap_2().child(text).child(
                    SegmentedBar::new_static([desktop, mobile])
                        .value(|value| *value)
                        .segment_gap(px(2.)),
                )
            }))
            .child(
                Button::new("update")
                    .label(action)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.updated = !this.updated;
                        let values = if this.updated { UPDATED } else { DESKTOP };
                        cx.notify();
                        this.desktop.set_data(values, cx);
                    })),
            )
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Dashboard::new))
            .detach_and_log_err(cx);
    });
}
