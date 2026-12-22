use gpui::*;
use gpui_kit::component::alert::Alert;
use harness::{ALERTS, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Alerts)
}

struct Alerts;

impl Scene for Alerts {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..ALERTS).map(|i| {
                let id = ("alert", i);
                let text = "The changes were saved to this device.";
                let alert = match i % 4 {
                    0 => Alert::info(id, text),
                    1 => Alert::success(id, text),
                    2 => Alert::warning(id, text),
                    _ => Alert::error(id, text),
                };
                alert.title(format!("Alert {i}"))
            }))
            .into_any_element()
    }
}
