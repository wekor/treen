use gpui::*;
use harness::{CHART_POINTS, CHARTS, Host, Scene};
use treen_ui::{AreaChart, BarChart, LineChart};

pub fn new(fixed: bool) -> Box<dyn Scene> {
    Box::new(Charts { fixed })
}

struct Charts {
    /// Keep the same values on every frame.
    fixed: bool,
}

impl Scene for Charts {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let frame = if self.fixed { 0 } else { frame };
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_4()
            .children((0..CHARTS).map(|i| {
                let data = (0..CHART_POINTS).map(move |k| (format!("P{k}"), ((k * 7 + i * 13 + frame) % 101) as f64));
                let id = ("chart", i);
                let chart = match i % 3 {
                    0 => BarChart::new(id, data)
                        .label(|row| row.0.clone())
                        .series("Value", |row| row.1)
                        .h(px(200.))
                        .into_any_element(),
                    1 => LineChart::new(id, data)
                        .label(|row| row.0.clone())
                        .series("Value", |row| row.1)
                        .h(px(200.))
                        .into_any_element(),
                    _ => AreaChart::new(id, data)
                        .label(|row| row.0.clone())
                        .series("Value", |row| row.1)
                        .h(px(200.))
                        .into_any_element(),
                };
                div().flex_none().w(px(360.)).child(chart)
            }))
            .into_any_element()
    }
}
