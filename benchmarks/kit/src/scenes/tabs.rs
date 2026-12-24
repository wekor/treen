use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::tab::{Tab, TabBar};
use harness::{Host, Scene, TABS};

pub fn new(count: bool) -> Box<dyn Scene> {
    Box::new(Tabs(count))
}

struct Tabs(bool);

impl Scene for Tabs {
    fn render(&mut self, frame: usize, _window: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        let selected = frame % TABS;
        let muted = cx.theme().muted_foreground;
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
                    .children((0..TABS).map(|i| {
                        // Kit has no count; its trailing slot takes the same small muted text.
                        Tab::new().label(format!("Tab {i}")).when(self.0, |tab| {
                            tab.suffix(div().text_xs().text_color(muted).child((i * 7).to_string()))
                        })
                    })),
            )
            .child(div().child(format!("Content {selected}")))
            .into_any_element()
    }
}
