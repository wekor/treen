use gpui::*;
use gpui_kit::component::radio::{Radio, RadioGroup};
use harness::{Host, RADIO_GROUPS, RADIO_OPTIONS, Scene};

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
                RadioGroup::new(("group", g))
                    .selected_index(Some((g + frame) % RADIO_OPTIONS))
                    .children((0..RADIO_OPTIONS).map(|j| Radio::new(("choice", j)).label(format!("Choice {j}"))))
            }))
            .into_any_element()
    }
}
