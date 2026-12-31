use gpui::*;
use gpui_kit::component::{
    Sizable,
    avatar::Avatar,
    button::{Button, ButtonGroup},
    form::{field, v_form},
    label::Label,
    scroll::{Scrollbar, ScrollbarMode},
    sidebar::{Sidebar, SidebarMenuItem},
};

pub fn label(s: String) -> impl IntoElement {
    Label::new(s)
}

pub fn button_group(id: usize, labels: [&'static str; 3]) -> impl IntoElement {
    ButtonGroup::new(id).outline().children(
        labels
            .into_iter()
            .map(|s| Button::new(s).label(s).on_click(|_, _, _| {})),
    )
}

pub fn avatar(src: ImageSource) -> impl IntoElement {
    Avatar::new().src(src).with_size(px(32.))
}

pub fn scrollbar(view: Stateful<Div>, h: &ScrollHandle, _: &mut Window, _: &mut App) -> Div {
    div()
        .size_full()
        .relative()
        .child(view)
        .child(Scrollbar::vertical(h).mode(ScrollbarMode::Always))
}

pub fn sidebar(_: &App) -> Div {
    div().size_full().flex().child(
        Sidebar::new("side")
            .header("Header")
            .footer("Footer")
            .children((0..20).map(|i| SidebarMenuItem::new(format!("Page {i}")))),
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
