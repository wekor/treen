use gpui::*;
use harness::{Host, Scene, TABS, TabWorkload};
use treen_ui::{Tab, TabBar};

pub fn new(workload: TabWorkload) -> Box<dyn Scene> {
    Box::new(Tabs(workload))
}

struct Tabs(TabWorkload);

impl Scene for Tabs {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let selected = self.0.selected(frame);
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                TabBar::new("tabs")
                    .selected_index(selected)
                    .children((0..TABS).map(|i| Tab::new().label(format!("Tab {i}")).count(self.0.count(i, frame)))),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
