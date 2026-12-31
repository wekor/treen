use super::*;

fn marked_label(name: &'static str) -> impl IntoElement {
    div().debug_selector(move || name.into()).child(
        Typography::body(gpui::text!(id = name, name))
            .selectable(true)
            .text_size(TEST_FONT_SIZE)
            .line_height(px(20.)),
    )
}

fn label_point(cx: &mut VisualTestContext, label: &'static str, x: f32) -> gpui::Point<gpui::Pixels> {
    let bounds = cx.debug_bounds(label).expect("label rendered");
    point(bounds.left() + px(x), bounds.top() + px(10.))
}

#[test]
fn sidebar_selection_is_local_and_a_drag_across_the_page_skips_the_sidebar() {
    struct Page;
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(marked_label("begin"))
                .child(
                    crate::Sidebar::new("left")
                        .h(px(112.))
                        .header(marked_label("side"))
                        .footer(marked_label("footer")),
                )
                .child(marked_label("end"))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    let begin = label_point(cx, "begin", 1.);
    let side = label_point(cx, "side", 1.);
    let footer = label_point(cx, "footer", 12.);
    let end = label_point(cx, "end", 12.);
    cx.simulate_mouse_down(begin, left, modifiers);
    cx.simulate_mouse_up(end, left, modifiers);
    assert_copy(cx, "begin\nen");
    cx.simulate_mouse_down(side, left, modifiers);
    cx.simulate_mouse_up(footer, left, modifiers);
    assert_copy(cx, "side\nfo");
    cx.simulate_mouse_down(side, left, modifiers);
    cx.simulate_mouse_up(end, left, modifiers);
    assert_copy(cx, "side\nfooter");
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    cx.simulate_mouse_down(end, left, shift);
    cx.simulate_mouse_up(end, left, shift);
    assert_copy(cx, "untouched");
}

#[test]
fn dragging_out_of_a_modal_does_not_copy_the_page_behind_it() {
    struct Page;
    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(marked_label("background"))
                .children(crate::modal_layers(window, cx))
        }
    }
    for overlay in [
        crate::Overlay::dialog(|d, _, _| d.child(div().pt(px(48.)).child(marked_label("dialog")))),
        crate::Overlay::sheet(|s, _, _| s.child(div().pt(px(48.)).child(marked_label("dialog")))),
    ] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Page);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            overlay.open(w, cx);
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let from = label_point(cx, "dialog", 24.);
        let to = label_point(cx, "background", 1.) + point(px(0.), px(12.));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        assert_copy(cx, "dial");
    }
}

#[test]
fn a_popover_keeps_its_selection_separate_from_the_trigger_page() {
    struct Page;
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(marked_label("outside")).child(
                crate::Popover::new("details")
                    .open(true)
                    .trigger(crate::Button::new("info").label("Info"))
                    .content(|_, _, _| marked_label("inside")),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let from = label_point(cx, "inside", 18.);
    let to = label_point(cx, "outside", 1.);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    assert_copy(cx, "ins");
}
