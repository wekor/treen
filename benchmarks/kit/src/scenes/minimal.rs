use gpui::*;
use gpui_kit::component::{
    IconName,
    button::{Button, ButtonVariants},
};
use harness::{Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Minimal)
}

/// The minimal page, also under the overlay scenes.
pub fn page() -> AnyElement {
    div()
        .p_4()
        .child(Button::new("save").primary().icon(IconName::Check).label("Save"))
        .into_any_element()
}

struct Minimal;

impl Scene for Minimal {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        page()
    }
}
