use super::*;

#[test]
fn a_right_click_opens_a_context_menu_and_escape_discards_it() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::ContextMenu), w, cx));
        redraw(w, cx);
        click_with(MouseButton::Right, preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
        assert!(treen::menu::context_menus(w, cx).is_some());
        press("escape", w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        assert!(treen::menu::context_menus(w, cx).is_none());
        assert!(treen::notification_list(w, cx).is_none());
    })
    .unwrap();
}

#[test]
fn dropdown_restores_its_button_after_confirmation_and_escape() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::DropdownMenu), w, cx));
        redraw(w, cx);
        click(preview(&view, 2, w, cx), w, cx);
        redraw(w, cx);
        press("down", w, cx);
        press("enter", w, cx);
        assert!(treen::notification_list(w, cx).is_some());
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let button = w.focused(cx).unwrap();
        press("enter", w, cx);
        assert!(!button.is_focused(w));
        press("escape", w, cx);
        assert!(button.is_focused(w));
    })
    .unwrap();
}

#[test]
fn both_menu_examples_close_one_submenu_at_a_time_and_return_focus() {
    for (page, index, key) in [
        (Component::DropdownMenu, 3, "down"),
        (Component::ContextMenu, 1, "shift-f10"),
    ] {
        let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
        app.update_window(handle, |_, w, cx| {
            view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
            redraw(w, cx);
            click(preview(&view, index, w, cx), w, cx);
            redraw(w, cx);
            if page == Component::DropdownMenu {
                press("escape", w, cx);
            }
        })
        .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let trigger = w.focused(cx).expect("focused menu trigger");
            press(key, w, cx);
            let menu = w.focused(cx).expect("open menu");
            assert_ne!(menu, trigger);
            for key in ["end", "right", "end", "right", "escape", "escape"] {
                press(key, w, cx);
                assert!(menu.is_focused(w));
            }
            assert!(treen::notification_list(w, cx).is_none());
            press("right", w, cx);
            press("enter", w, cx);
            assert!(trigger.is_focused(w));
            assert!(treen::notification_list(w, cx).is_some());
        })
        .unwrap();
    }
}

#[test]
fn popover_toggles_once_and_restores_focus_on_escape() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Popover), w, cx));
        redraw(w, cx);
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    let panel = app
        .update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let panel = w.focused(cx).unwrap();
            press("escape", w, cx);
            panel
        })
        .unwrap();
    let button = app
        .update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let button = w.focused(cx).unwrap();
            assert_ne!(button, panel);
            press("space", w, cx);
            button
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(panel.is_focused(w));
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(button.is_focused(w));
        press("enter", w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(panel.is_focused(w));
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(!button.is_focused(w));
        assert!(!panel.is_focused(w));
    })
    .unwrap();
}
