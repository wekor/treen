use gpui::*;
use harness::{DATE_PICKERS, FRAMES, Host, Scene, WARMUP};
use treen_ui::{DatePicker, DateSelection};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    // The benchmark does not depend on chrono, so the first date comes from its text.
    let (mut date, _) = DateSelection::Day("2026-01-01".parse().expect("valid date")).bounds();
    let days = (0..DATE_PICKERS + WARMUP + FRAMES + 1)
        .map(|_| {
            let day = DateSelection::Day(date);
            date = date.succ_opt().expect("in range");
            day
        })
        .collect();
    Box::new(Pickers { days })
}

struct Pickers {
    /// 2026-01-01 plus n days at index n.
    days: Vec<DateSelection>,
}

impl Scene for Pickers {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let pickers = (0..DATE_PICKERS).map(|k| {
            div()
                .w(px(220.))
                .child(DatePicker::new(("picker", k), self.days[k + frame]))
        });
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .p_4()
            .children(pickers)
            .into_any_element()
    }
}
