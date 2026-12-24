use gpui::*;
use harness::{Host, Scene, TABS};
use treen_ui::{Tab, TabBar};

pub fn new(count: bool) -> Box<dyn Scene> {
    Box::new(Tabs(count))
}

struct Tabs(bool);

impl Scene for Tabs {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let selected = frame % TABS;
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                TabBar::new("tabs")
                    .selected_index(selected)
                    .children((0..TABS).map(|i| Tab::new().label(format!("Tab {i}")).count(self.0.then_some(i * 7)))),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
