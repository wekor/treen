use gpui::*;
use gpui_kit::component::kbd::Kbd;
use harness::{Host, KBDS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    let strokes =
        ["cmd-s", "ctrl-shift-p", "alt-enter", "escape"].map(|s| Keystroke::parse(s).expect("valid keystroke"));
    Box::new(Kbds { strokes })
}

struct Kbds {
    strokes: [Keystroke; 4],
}

impl Scene for Kbds {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..KBDS).map(|i| Kbd::new(self.strokes[i % self.strokes.len()].clone())))
            .into_any_element()
    }
}
