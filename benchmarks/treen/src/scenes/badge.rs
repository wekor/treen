use gpui::*;
use harness::{BADGES, Host, Scene};
use treen_ui::Badge;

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
                let badge = match i % 4 {
                    0 => Badge::secondary(),
                    1 => Badge::primary(),
                    2 => Badge::success(),
                    _ => Badge::destructive(),
                };
                let badge = if (i + frame).is_multiple_of(2) {
                    badge.outline()
                } else {
                    badge
                };
                badge.label(format!("Tag {i}"))
            }))
            .into_any_element()
    }
}
