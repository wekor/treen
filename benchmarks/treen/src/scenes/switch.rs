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
                // Treen's switch has no visible label of its own; the text sits beside it.
                let label = SharedString::from(format!("Setting {i}"));
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Switch::new(("switch", i))
                            .accessibility_label(label.clone())
                            .checked((i + frame).is_multiple_of(2)),
                    )
                    .child(label)
            }))
            .into_any_element()
    }
}
