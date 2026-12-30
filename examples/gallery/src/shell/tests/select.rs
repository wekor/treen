use super::*;

#[test]
fn selectable_previews_commit_from_the_menu_and_the_search_editor() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Select), w, cx));
        redraw(w, cx);
        for i in [0, 2, 3, 4] {
            click(preview(&view, i + 1, w, cx), w, cx);
            redraw(w, cx);
            press("down", w, cx);
            press("enter", w, cx);
            let values = view.read(cx).examples.select[i]
                .get()
                .unwrap()
                .read(cx)
                .selected_values();
            if i >= 3 {
                assert_eq!(values, ["photo", "video", "audio"], "preview {i}");
                press("escape", w, cx);
            } else {
                assert_eq!(values, ["video"], "preview {i}");
            }
        }
        click(preview(&view, 2, w, cx), w, cx);
        redraw(w, cx);
        press("down", w, cx);
        press("enter", w, cx);
        assert_eq!(
            view.read(cx).examples.select[1]
                .get()
                .unwrap()
                .read(cx)
                .selected_index(),
            Some(0)
        );
    })
    .unwrap();
}

#[test]
fn a_pointer_can_pick_the_second_option_directly_below_the_field() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Select), w, cx));
        redraw(w, cx);
        // Leave room below the basic field for a downward-opening list.
        view.read(cx).detail.scroll_to_top_of_item(3);
        redraw(w, cx);
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.advance_clock(std::time::Duration::from_millis(200));
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let row = preview(&view, 1, w, cx) + point(px(0.), px(66.));
        click(row, w, cx);
        assert_eq!(
            view.read(cx).examples.select[0]
                .get()
                .unwrap()
                .read(cx)
                .selected_index(),
            Some(1)
        );
    })
    .unwrap();
}

#[test]
fn a_long_select_reopens_at_the_keyboard_selection() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Select), w, cx));
        let select = view.read(cx).examples.select[0].get().unwrap().clone();
        select.update(cx, |state, cx| {
            let items = (0..1000)
                .map(|i| treen::SelectItem::new(i.to_string(), format!("Choice {i}")))
                .collect();
            state.set_items(items, w, cx);
            state.set_selected_index(Some(999), w, cx);
        });
        redraw(w, cx);
        // Leave room below the basic field for a downward-opening list.
        view.read(cx).detail.scroll_to_top_of_item(3);
        redraw(w, cx);
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
        press("up", w, cx);
        press("enter", w, cx);
        assert_eq!(select.read(cx).selected_index(), Some(998));
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.advance_clock(std::time::Duration::from_millis(200));
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        // A click near the top of the menu must still pick an option near the end of the list.
        click(preview(&view, 1, w, cx) + point(px(0.), px(66.)), w, cx);
        let picked = view.read(cx).examples.select[0]
            .get()
            .unwrap()
            .read(cx)
            .selected_index()
            .unwrap();
        assert!((980..998).contains(&picked), "picked {picked}");
    })
    .unwrap();
}

#[test]
fn a_searchable_popup_near_the_window_bottom_flips_above_its_trigger() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(620.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Select), w, cx));
        redraw(w, cx);
        click(preview(&view, 5, w, cx), w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.advance_clock(std::time::Duration::from_millis(200));
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        // The second of three options is now above the field and below the editor.
        click(preview(&view, 5, w, cx) - point(px(0.), px(66.)), w, cx);
        assert_eq!(
            view.read(cx).examples.select[4]
                .get()
                .unwrap()
                .read(cx)
                .selected_values(),
            ["photo", "video", "audio"]
        );
    })
    .unwrap();
}
