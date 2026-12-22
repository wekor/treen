use gpui::*;
use gpui_kit::component::WindowExt as _;
use harness::{After, Host, OVERLAY_PERIOD, SHEET_ROWS, SHEET_WIDTH, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Sheet)
}

struct Sheet;

impl Scene for Sheet {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        super::minimal::page()
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        let phase = frame % OVERLAY_PERIOD;
        if phase == 0 {
            Some(Box::new(|window, cx| {
                // `open_sheet` places it at the right.
                window.open_sheet(cx, |sheet, _, _| {
                    sheet
                        .title("Details")
                        .size(px(SHEET_WIDTH))
                        .children((0..SHEET_ROWS).map(|i| div().py_1().child(format!("Row {i}"))))
                });
            }))
        } else if phase == OVERLAY_PERIOD / 2 {
            Some(Box::new(|window, cx| window.close_sheet(cx)))
        } else {
            None
        }
    }
}
