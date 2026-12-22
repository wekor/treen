use gpui::*;
use gpui_kit::component::button::{Button, ButtonVariants};
use harness::{BUTTONS, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Buttons)
}

struct Buttons;

impl Scene for Buttons {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .p_4()
            .children((0..BUTTONS).map(|i| {
                let button = Button::new(("button", i))
                    .label(format!("Button {i}"))
                    .loading((i + frame).is_multiple_of(10));
                match i % 4 {
                    0 => button.primary(),
                    1 => button.secondary(),
                    2 => button.outline(),
                    _ => button.ghost(),
                }
            }))
            .into_any_element()
    }
}
