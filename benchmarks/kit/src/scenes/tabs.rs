use gpui::*;
use gpui_kit::component::tab::{Tab, TabBar};
use harness::{Host, Scene, TABS};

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
                // Segmented, like Treen's only tab bar: both slide a spring indicator to the selected tab.
                TabBar::new("tabs")
                    .segmented()
                    .selected_index(selected)
                    .children((0..TABS).map(|i| Tab::new().label(format!("Tab {i}")))),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
