use gpui::*;
use harness::{CALENDARS, Host, Scene};
use treen_ui::{Calendar, DateSelection};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    // Days 1 to 28 of twelve six-row months, parsed once.
    let days = (0..CALENDARS)
        .map(|k| {
            (1..=28)
                .map(|d| day(&format!("{}-{d:02}", harness::SIX_WEEKS[k])))
                .collect()
        })
        .collect();
    Box::new(Calendars { days })
}

/// The benchmark does not depend on chrono, so the date comes from its text.
fn day(text: &str) -> DateSelection {
    DateSelection::Day(text.parse().expect("valid date"))
}

struct Calendars {
    days: Vec<Vec<DateSelection>>,
}

impl Scene for Calendars {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let calendars = (0..CALENDARS).map(|k| Calendar::new(("calendar", k), self.days[k][(k + frame) % 28]));
        div()
            .flex()
            .flex_wrap()
            .gap_6()
            .p_4()
            .children(calendars)
            .into_any_element()
    }
}
