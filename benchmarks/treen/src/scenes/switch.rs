use gpui::*;
use harness::{Host, SWITCHES, Scene};
use treen_ui::Switch;

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Switches)
}

struct Switches;

impl Scene for Switches {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .p_4()
            .children((0..SWITCHES).map(|i| {
                Switch::new(("switch", i))
                    .label(format!("Setting {i}"))
                    .checked((i + frame).is_multiple_of(2))
            }))
            .into_any_element()
    }
}
