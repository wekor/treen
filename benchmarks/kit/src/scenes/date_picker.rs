use gpui::*;
use gpui_kit::component::{
    calendar::Date,
    date_picker::{DatePicker, DatePickerState},
};
use harness::{After, DATE_PICKERS, FRAMES, Host, Scene, WARMUP};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    // The benchmark does not depend on jiff, so the first date comes from its text.
    let first = Date::Single(Some("2026-01-01".parse().expect("valid date")));
    let mut date = first.start().expect("a date");
    let days: Vec<Date> = (0..DATE_PICKERS + WARMUP + FRAMES + 1)
        .map(|_| {
            let day = Date::from(date);
            date = date.tomorrow().expect("in range");
            day
        })
        .collect();
    let states = (0..DATE_PICKERS)
        .map(|k| {
            cx.new(|cx| {
                let mut state = DatePickerState::new(window, cx);
                state.set_date(days[k], window, cx);
                state
            })
        })
        .collect();
    Box::new(Pickers { days, states })
}

struct Pickers {
    /// 2026-01-01 plus n days at index n.
    days: Vec<Date>,
    states: Vec<Entity<DatePickerState>>,
}

impl Scene for Pickers {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let pickers = self
            .states
            .iter()
            .map(|state| div().w(px(220.)).child(DatePicker::new(state)));
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .p_4()
            .children(pickers)
            .into_any_element()
    }

    /// Kit's picker keeps its date in a state entity.
    fn step(&mut self, frame: usize, window: &mut Window, cx: &mut Context<Host>) -> After {
        for (k, state) in self.states.iter().enumerate() {
            let date = self.days[k + frame];
            state.update(cx, |state, cx| state.set_date(date, window, cx));
        }
        None
    }
}
