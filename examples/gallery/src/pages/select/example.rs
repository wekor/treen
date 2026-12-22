use std::time::Duration;
use treen::{Badge, Button, MissingSelection, Select, SelectState, SelectableItem, form_field, prelude::*};

#[derive(Clone)]
struct Team {
    id: u32,
    name: &'static str,
}

impl SelectableItem for Team {
    type Value = u32;

    fn value(&self) -> &u32 {
        &self.id
    }
    fn label(&self) -> SharedString {
        self.name.into()
    }

    fn render_item(&self, _: &App) -> Option<AnyElement> {
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(self.name)
                .child(div().text_xs().child(format!("#{}", self.id)))
                .into_any_element(),
        )
    }

    fn render_value(&self, _: &App) -> Option<AnyElement> {
        Some(Badge::secondary().label(self.name).into_any_element())
    }
}

const SAVED: [u32; 2] = [2, 4];

pub struct Teams {
    choices: Entity<SelectState<Team>>,
    loading: bool,
    alternate: bool,
}

impl Teams {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let items = vec![Team { id: 2, name: "设计" }, Team { id: 4, name: "研发" }];
        let state = SelectState::with_selected_values(items, &SAVED, cx)
            .missing_selection(MissingSelection::KeepInMenu)
            .searchable(true);
        let choices = state.on_change(cx, |_, _, cx| cx.notify());
        let mut view = Self {
            choices,
            loading: false,
            alternate: false,
        };
        view.refresh(window, cx);
        view
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        cx.notify();
        cx.spawn_in(window, async move |view, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            view.update_in(cx, |view, window, cx| {
                let mut items = vec![
                    Team { id: 1, name: "产品" },
                    Team { id: 2, name: "设计" },
                    Team { id: 3, name: "运营" },
                    Team { id: 4, name: "研发" },
                ];
                // Omit Operations on alternate requests. Keep it removable if selected.
                if view.alternate {
                    items.retain(|team| team.id != 3);
                    items.reverse();
                }
                view.alternate = !view.alternate;
                view.choices.update(cx, |s, cx| s.set_items(items, window, cx));
                view.loading = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Teams {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let values = self.choices.read(cx).selected_values();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(form_field(
                "参与团队",
                Select::new(&self.choices).placeholder("选择团队"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().text_xs().child(format!("ID  {values:?}")))
                    .child(
                        Button::new("refresh")
                            .outline()
                            .label("刷新")
                            .loading(self.loading)
                            .on_click(cx.listener(|view, _, w, cx| view.refresh(w, cx))),
                    )
                    .child(
                        Button::new("restore")
                            .label("回填")
                            .on_click(cx.listener(|view, _, w, cx| {
                                view.choices.update(cx, |s, cx| s.set_selected_values(&SAVED, w, cx));
                                cx.notify();
                            })),
                    ),
            )
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Teams::new))
            .detach_and_log_err(cx);
    });
}
