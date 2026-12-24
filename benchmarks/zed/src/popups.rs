use gpui::*;
use harness::{After, Host, MENU_ITEMS, MENU_SEPARATOR_EVERY, POPOVERS, SELECT_ITEMS, Scene};

pub fn new(name: &'static str, window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    if name == "popover" {
        return Box::new(Popovers::default());
    }
    cx.bind_keys([gpui::KeyBinding::new("down", menu::SelectNext, Some("menu"))]);
    if name == "submenu" {
        cx.bind_keys([
            KeyBinding::new("up", menu::SelectPrevious, Some("menu")),
            KeyBinding::new("right", menu::SelectChild, Some("menu")),
            KeyBinding::new("left", menu::SelectParent, Some("menu")),
        ]);
        let depth = harness::shared::SubmenuDepth::default();
        let menu = ui::ContextMenu::build(window, cx, |m, _, _| level(m, 1, depth.clone()));
        return harness::shared::submenu(menu, depth);
    }
    let select = name == "select";
    let count = if select { SELECT_ITEMS } else { MENU_ITEMS };
    let menu = ui::ContextMenu::build(window, cx, |mut m, _, _| {
        for i in 0..count {
            let text = if select {
                format!("Item {i}")
            } else {
                format!("Command {i}")
            };
            m = m.entry(text, None, |_, _| {});
            if !select && (i + 1) % MENU_SEPARATOR_EVERY == 0 {
                m = m.separator();
            }
        }
        m
    });
    Box::new(Menu {
        select,
        menu,
        handle: Default::default(),
        last: None,
    })
}

struct Menu {
    select: bool,
    menu: Entity<ui::ContextMenu>,
    handle: ui::PopoverMenuHandle<ui::ContextMenu>,
    last: Option<usize>,
}
impl Scene for Menu {
    fn render(&mut self, _: usize, _: &mut Window, _: &mut Context<Host>) -> AnyElement {
        if self.select {
            div().p_4().child(
                div().w(px(240.)).child(
                    ui::DropdownMenu::new("select", "Select", self.menu.clone())
                        .full_width(true)
                        .handle(self.handle.clone()),
                ),
            )
        } else {
            let m = self.menu.clone();
            div().p_4().flex().child(
                ui::PopoverMenu::new("menu")
                    .trigger(ui::Button::new("commands", "Commands"))
                    .with_handle(self.handle.clone())
                    .menu(move |_, _| Some(m.clone())),
            )
        }
        .into_any_element()
    }
    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.handle.show(window, cx);
        assert!(self.handle.is_deployed());
        None
    }
    fn step(&mut self, frame: usize, _: &mut Window, cx: &mut Context<Host>) -> After {
        let idx = self.menu.read(cx).selected_index();
        if frame > 1 {
            assert!(
                self.handle.is_deployed() && idx.is_some() && idx != self.last,
                "selection did not advance"
            );
        }
        self.last = idx;
        harness::key("down")
    }
    fn redraw(&self) -> bool {
        false
    }
}

struct Content(FocusHandle);
impl Focusable for Content {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.clone()
    }
}
impl EventEmitter<DismissEvent> for Content {}
impl Render for Content {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.0).child(
            ui::Popover::new().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Popover 0"))
                    .child("Three batches are waiting for review.")
                    .child("The oldest one was uploaded yesterday.")
                    .child("Reviewers are notified when a batch changes."),
            ),
        )
    }
}
#[derive(Default)]
struct Popovers(ui::PopoverMenuHandle<Content>);
impl Scene for Popovers {
    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.0.show(window, cx);
        assert!(self.0.is_deployed());
        None
    }
    fn step(&mut self, _: usize, _: &mut Window, _: &mut Context<Host>) -> After {
        assert!(self.0.is_deployed());
        None
    }
    fn render(&mut self, _: usize, _: &mut Window, _: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .flex_wrap()
            .gap_2()
            .children((0..POPOVERS).map(|i| {
                let trigger = ui::PopoverMenu::new(("popover", i))
                    .trigger(ui::Button::new(("open", i), format!("Open {i}")))
                    .menu(|_, cx| Some(cx.new(|cx| Content(cx.focus_handle()))));
                if i == 0 {
                    trigger.with_handle(self.0.clone())
                } else {
                    trigger
                }
            }))
            .into_any_element()
    }
}

fn level(mut m: ui::ContextMenu, depth: usize, probe: harness::shared::SubmenuDepth) -> ui::ContextMenu {
    for i in 0..harness::SUBMENU_ITEMS - 1 {
        let label = format!("Command {i}");
        if i == 1 && depth < 3 {
            let probe = probe.clone();
            m = m.submenu(label, move |m, _, _| level(m, depth + 1, probe.clone()));
        } else {
            m = m.entry(label, None, |_, _| {});
        }
    }
    m.custom_entry(move |_, _| probe.last_row(depth), |_, _| {})
}
