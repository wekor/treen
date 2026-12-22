use gpui::*;
use gpui_kit::component::{WindowExt as _, notification::Notification};
use harness::{After, Host, NOTIFICATION_EVERY, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Notifications)
}

struct Notifications;

impl Scene for Notifications {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        super::minimal::page()
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        if !frame.is_multiple_of(NOTIFICATION_EVERY) {
            return None;
        }
        let n = frame / NOTIFICATION_EVERY;
        Some(Box::new(move |window, cx| {
            let note = Notification::info("Your profile changes were stored.").title(format!("Saved {n}"));
            window.push_notification(note, cx);
        }))
    }
}
