use gpui::*;
use harness::{Host, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(super::form::Form::new(true, window, cx))
}
