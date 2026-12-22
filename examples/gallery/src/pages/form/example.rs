use std::time::Duration;
use treen::{Button, Input, InputEvent, InputState, form_field, prelude::*};

#[derive(PartialEq)]
enum Status {
    Editing,
    Invalid,
    Saving,
    Failed,
    Saved,
}

pub struct ProjectForm {
    name: Entity<InputState>,
    status: Status,
    fail_once: bool,
}

impl ProjectForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("输入项目名称"));
        cx.subscribe(&name, |form, _, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                if form.status != Status::Invalid || !form.name.read(cx).value().trim().is_empty() {
                    form.status = Status::Editing;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => form.submit(cx),
            _ => {}
        })
        .detach();
        Self {
            name,
            status: Status::Editing,
            fail_once: true,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Saving {
            return;
        }
        let name = self.name.read(cx).value();
        if name.trim().is_empty() {
            self.status = Status::Invalid;
            cx.notify();
            return;
        }

        self.status = Status::Saving;
        cx.notify();
        // Simulate one failed request. Keep the draft so the user can edit or retry.
        let fail = std::mem::take(&mut self.fail_once);
        cx.spawn(async move |form, cx| {
            cx.background_executor().timer(Duration::from_millis(450)).await;
            form.update(cx, |form, cx| {
                form.status = if fail { Status::Failed } else { Status::Saved };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saving = self.status == Status::Saving;
        let message = match self.status {
            Status::Failed => "保存失败，已保留输入。请重试。",
            Status::Saved => "项目已保存",
            _ => "首次有效提交会模拟网络失败",
        };
        div()
            .w_full()
            .max_w(px(360.))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                form_field("项目名称", Input::new(&self.name).read_only(saving))
                    .required(true)
                    .error((self.status == Status::Invalid).then(|| "请填写项目名称".into())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_xs().child(message))
                    .child(
                        Button::new("submit")
                            .label(if self.status == Status::Failed {
                                "重试"
                            } else {
                                "保存"
                            })
                            .loading(saving)
                            .on_click(cx.listener(|form, _, _, cx| form.submit(cx))),
                    ),
            )
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(ProjectForm::new))
            .detach_and_log_err(cx);
    });
}
