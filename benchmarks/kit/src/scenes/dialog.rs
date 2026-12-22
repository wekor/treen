use gpui::*;
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};
use harness::{After, Host, OVERLAY_PERIOD, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let input = cx.new(|cx| InputState::new(window, cx).default_value("Ada Lovelace"));
    Box::new(Dialog { input })
}

struct Dialog {
    input: Entity<InputState>,
}

impl Scene for Dialog {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        super::minimal::page()
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        let phase = frame % OVERLAY_PERIOD;
        if phase == 0 {
            let input = self.input.clone();
            Some(Box::new(move |window, cx| {
                window.open_dialog(cx, move |dialog, _, _| {
                    dialog
                        .title("Edit profile")
                        .child(div().child("Changes apply to every device signed in to this account."))
                        .child(Input::new(&input))
                        .footer(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(Button::new("cancel").outline().label("Cancel"))
                                .child(Button::new("ok").primary().label("Save")),
                        )
                });
            }))
        } else if phase == OVERLAY_PERIOD / 2 {
            Some(Box::new(|window, cx| window.close_dialog(cx)))
        } else {
            None
        }
    }
}
