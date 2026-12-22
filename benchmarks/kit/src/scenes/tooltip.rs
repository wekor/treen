use gpui::*;
use gpui_kit::component::{Sizable, button::Button};
use harness::{After, Host, Scene, TOOLTIP_DWELL, TOOLTIPS};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Tooltips)
}

const COLUMNS: usize = 20;
const CELL: Size<f32> = Size {
    width: 56.,
    height: 32.,
};
const ORIGIN: f32 = 16.;

struct Tooltips;

impl Scene for Tooltips {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p(px(ORIGIN))
            .child(
                div()
                    .w(px(COLUMNS as f32 * CELL.width))
                    .flex()
                    .flex_wrap()
                    .children((0..TOOLTIPS).map(|i| {
                        div()
                            .w(px(CELL.width))
                            .h(px(CELL.height))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Button::new(("tip", i))
                                    .small()
                                    .label(format!("{i}"))
                                    .tooltip(format!("Tooltip {i}")),
                            )
                    })),
            )
            .into_any_element()
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        let i = (frame / TOOLTIP_DWELL) % TOOLTIPS;
        let (column, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
        harness::hover(point(
            px(ORIGIN + (column + 0.5) * CELL.width),
            px(ORIGIN + (row + 0.5) * CELL.height),
        ))
    }
}
