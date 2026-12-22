use gpui::*;
use gpui_kit::component::calendar::{Calendar, CalendarState, Date};
use harness::{After, CALENDARS, Host, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    // Days 1 to 28 of twelve six-row months, parsed once.
    let days: Vec<Vec<Date>> = (0..CALENDARS)
        .map(|k| {
            (1..=28)
                .map(|d| day(&format!("{}-{d:02}", harness::SIX_WEEKS[k])))
                .collect()
        })
        .collect();
    let states = (0..CALENDARS)
        .map(|k| {
            let date = days[k][k % 28];
            cx.new(|cx| {
                let mut state = CalendarState::new(window, cx);
                state.set_date(date, window, cx);
                state
            })
        })
        .collect();
    Box::new(Calendars { days, states })
}

/// Parse each date once before the measured loop.
fn day(text: &str) -> Date {
    Date::Single(Some(text.parse().expect("valid date")))
}

struct Calendars {
    days: Vec<Vec<Date>>,
    states: Vec<Entity<CalendarState>>,
}

impl Scene for Calendars {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let calendars = self
            .states
            .iter()
            .map(|state| Calendar::new(state).first_day_of_week(jiff::civil::Weekday::Monday));
        div()
            .flex()
            .flex_wrap()
            .gap_6()
            .p_4()
            .children(calendars)
            .into_any_element()
    }

    /// Kit's calendar keeps its date in a state entity.
    fn step(&mut self, frame: usize, window: &mut Window, cx: &mut Context<Host>) -> After {
        for (k, state) in self.states.iter().enumerate() {
            let date = self.days[k][(k + frame) % 28];
            state.update(cx, |state, cx| state.set_date(date, window, cx));
        }
        None
    }
}
