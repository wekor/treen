use gpui::*;
use gpui_kit::component::chart::{AreaChart, BarChart, LineChart};
use harness::{CHART_POINTS, CHARTS, Host, Scene};

// At 360 px Treen fits ten category labels for P0 through P47. Kit otherwise paints all 48.
const CATEGORY_TICKS: usize = 10;
// Treen fits the generated values to 0, 20, ..., 100.
const VALUE_TICKS: usize = 6;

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
                    0 => BarChart::new(data)
                        .id(id)
                        .appear(false)
                        .band_tick_count(CATEGORY_TICKS)
                        .value_axis(true)
                        .value_tick_count(VALUE_TICKS)
                        .grid_dashed(false)
                        .band(|row: &(String, f64)| row.0.clone())
                        .value(|row: &(String, f64)| row.1)
                        .into_any_element(),
                    1 => LineChart::new(data)
                        .id(id)
                        .appear(false)
                        .x_tick_count(CATEGORY_TICKS)
                        .y_axis(true)
                        .y_tick_count(VALUE_TICKS)
                        .grid_dashed(false)
                        .x(|row: &(String, f64)| row.0.clone())
                        .y(|row: &(String, f64)| row.1)
                        .into_any_element(),
                    _ => AreaChart::new(data)
                        .id(id)
                        .appear(false)
                        .x_tick_count(CATEGORY_TICKS)
                        .y_axis(true)
                        .y_tick_count(VALUE_TICKS)
                        .grid_dashed(false)
                        .x(|row: &(String, f64)| row.0.clone())
                        .y(|row: &(String, f64)| row.1)
                        .into_any_element(),
                };
                div().flex_none().w(px(360.)).h(px(200.)).child(chart)
            }))
            .into_any_element()
    }
}
