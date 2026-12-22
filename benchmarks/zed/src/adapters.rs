use gpui::*;
use ui::WithScrollbar as _;

pub fn label(s: String) -> impl IntoElement {
    ui::Label::new(s)
}

pub fn avatar(src: ImageSource) -> impl IntoElement {
    ui::Avatar::new(src).size(px(32.))
}

pub fn scrollbar(view: Stateful<Div>, h: &ScrollHandle, w: &mut Window, cx: &mut App) -> Div {
    div().size_full().relative().child(
        view.custom_scrollbars(
            ui::Scrollbars::always_visible(ui::ScrollAxes::Vertical)
                .tracked_scroll_handle(h)
                .id("bar"),
            w,
            cx,
        ),
    )
}
