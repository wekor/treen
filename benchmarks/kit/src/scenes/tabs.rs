use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::tab::{Tab, TabBar};
use harness::{Host, Scene, TABS, TabWorkload};

pub fn new(workload: TabWorkload) -> Box<dyn Scene> {
    Box::new(Tabs(workload))
}

struct Tabs(TabWorkload);

impl Scene for Tabs {
    fn render(&mut self, frame: usize, _window: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        let selected = self.0.selected(frame);
        let muted = cx.theme().muted_foreground;
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                // Match Treen's default segmented bar and its spring indicator.
                TabBar::new("tabs")
                    .segmented()
                    .selected_index(selected)
                    .children((0..TABS).map(|i| {
                        // Kit has no count; its trailing slot takes the same small muted text.
                        Tab::new()
                            .label(format!("Tab {i}"))
                            .when_some(self.0.count(i, frame), |tab, count| {
                                tab.suffix(div().text_xs().text_color(muted).child(count.to_string()))
                            })
                    })),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
