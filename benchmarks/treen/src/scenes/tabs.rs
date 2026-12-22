use gpui::*;
use harness::{Host, Scene, TABS};
use treen_ui::{Tab, TabBar};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Tabs)
}

struct Tabs;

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
                    .children((0..TABS).map(|i| Tab::new().label(format!("Tab {i}")))),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
