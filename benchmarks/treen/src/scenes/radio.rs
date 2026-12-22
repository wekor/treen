use gpui::*;
use harness::{Host, RADIO_GROUPS, RADIO_OPTIONS, Scene};
use treen_ui::{Radio, RadioGroup};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Radios)
}

struct Radios;

impl Scene for Radios {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .p_4()
            .children((0..RADIO_GROUPS).map(|g| {
                let selected = (g + frame) % RADIO_OPTIONS;
                RadioGroup::new(("group", g)).children((0..RADIO_OPTIONS).map(|j| {
                    Radio::new(("choice", j))
                        .label(format!("Choice {j}"))
                        .checked(j == selected)
                }))
            }))
            .into_any_element()
    }
}
