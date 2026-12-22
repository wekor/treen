use gpui::*;
use gpui_kit::component::{Sizable, avatar::Avatar};
use harness::{AVATARS, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Avatars)
}

struct Avatars;

impl Scene for Avatars {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            // Treen's default size, 32 px; Kit's medium is 48.
            .children((0..AVATARS).map(|i| Avatar::new().name(format!("User {i} Name")).with_size(px(32.))))
            .into_any_element()
    }
}
