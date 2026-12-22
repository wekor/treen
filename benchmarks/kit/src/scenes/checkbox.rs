use gpui::*;
use gpui_kit::component::checkbox::Checkbox;
use harness::{CHECKBOXES, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Checkboxes)
}

struct Checkboxes;

impl Scene for Checkboxes {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_3()
            .p_4()
            .children((0..CHECKBOXES).map(|i| {
                Checkbox::new(("checkbox", i))
                    .label(format!("Option {i}"))
                    .checked((i + frame).is_multiple_of(2))
            }))
            .into_any_element()
    }
}
