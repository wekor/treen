use gpui::*;
use treen_ui::*;

pub fn label(s: String) -> impl IntoElement {
    Typography::body(s)
}

pub fn button_group(id: usize, labels: [&'static str; 3]) -> impl IntoElement {
    ButtonGroup::new().id(id).outline().children(
        labels
            .into_iter()
            .map(|s| Button::new(s).label(s).on_click(|_, _, _| {})),
    )
}

pub fn avatar(src: ImageSource) -> impl IntoElement {
    Avatar::new().src(src)
}

pub fn scrollbar(view: Stateful<Div>, h: &ScrollHandle, _: &mut Window, _: &mut App) -> Div {
    div()
        .size_full()
        .relative()
        .child(view)
        .child(Scrollbar::vertical(h).auto_hide(false))
}

pub fn cards(_: &App) -> Div {
    div()
        .size_full()
        .overflow_hidden()
        .p_4()
        .flex()
        .flex_wrap()
        .gap_2()
        .children((0_usize..100).map(|i| {
            Card::new()
                .id(("card", i))
                .w(px(200.))
                .title(format!("Card {i}"))
                .description("A short description.")
                .child("Body")
        }))
}

pub fn sidebar(_: &App) -> Div {
    div().size_full().flex().child(
        Sidebar::new("side")
            .header("Header")
            .footer("Footer")
            .items((0_usize..20).map(|i| SidebarItem::new(i, format!("Page {i}")))),
    )
}

pub fn form_grid(_: &App) -> Div {
    div()
        .size_full()
        .p_4()
        .overflow_hidden()
        .child(v_form().columns(2).children((0..100).map(|i| {
            field()
                .label(format!("Field {i}"))
                .child(div().child(format!("Value {i}")))
        })))
}
