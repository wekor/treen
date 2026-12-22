use gpui::*;
use harness::{AVATARS, Host, Scene};
use treen_ui::Avatar;

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Avatars)
}

/// The first letters of the first two words, which Kit derives from the name. Treen shows one
/// letter by default, so pass the same two as fallback text.
fn initials(name: &str) -> String {
    name.split(' ').filter_map(|word| word.chars().next()).take(2).collect()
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
            .children((0..AVATARS).map(|i| {
                let name = format!("User {i} Name");
                Avatar::new().fallback(initials(&name)).name(name)
            }))
            .into_any_element()
    }
}
