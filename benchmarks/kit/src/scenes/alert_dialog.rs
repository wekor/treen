use gpui::*;
use gpui_kit::component::WindowExt as _;
use harness::{After, Host, OVERLAY_PERIOD, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(AlertDialog)
}

struct AlertDialog;

impl Scene for AlertDialog {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        super::minimal::page()
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        let phase = frame % OVERLAY_PERIOD;
        if phase == 0 {
            Some(Box::new(|window, cx| {
                window.open_alert_dialog(cx, |dialog, _, _| {
                    dialog
                        .title("Discard changes?")
                        .description("Your unsaved edits to this profile will be lost.")
                        .show_cancel(true)
                        .cancel_text("Cancel")
                        .ok_text("Continue")
                });
            }))
        } else if phase == OVERLAY_PERIOD / 2 {
            Some(Box::new(|window, cx| window.close_dialog(cx)))
        } else {
            None
        }
    }
}
