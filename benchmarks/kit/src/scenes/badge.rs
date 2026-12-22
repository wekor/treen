use gpui::*;
use gpui_kit::component::tag::Tag;
use harness::{BADGES, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Badges)
}

struct Badges;

impl Scene for Badges {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..BADGES).map(|i| {
                let tag = match i % 4 {
                    0 => Tag::secondary(),
                    1 => Tag::primary(),
                    2 => Tag::success(),
                    _ => Tag::danger(),
                };
                let tag = if (i + frame).is_multiple_of(2) {
                    tag.outline()
                } else {
                    tag
                };
                tag.child(format!("Tag {i}"))
            }))
            .into_any_element()
    }
}
