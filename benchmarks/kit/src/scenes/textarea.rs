use gpui::*;
use gpui_kit::component::input::{Textarea, TextareaState};
use harness::{After, Host, Scene, TEXTAREA_LINES, TEXTAREA_ROWS};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let text = (0..TEXTAREA_LINES)
        .map(|n| format!("Line {n} lorem ipsum dolor sit amet"))
        .collect::<Vec<_>>()
        .join("\n");
    let area = cx.new(|cx| TextareaState::new(window, cx).rows(TEXTAREA_ROWS).default_value(text));
    Box::new(Area { area })
}

struct Area {
    area: Entity<TextareaState>,
}

impl Scene for Area {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .p_4()
            .child(Textarea::new(&self.area))
            .into_any_element()
    }

    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.area.update(cx, |area, cx| area.focus(window, cx));
        harness::key("cmd-down")
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::typing(frame)
    }

    fn redraw(&self) -> bool {
        false
    }
}
