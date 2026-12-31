use super::*;

#[test]
fn date_picker_cancels_a_partial_range_and_restores_the_trigger() {
    use treen::DateSelection;
    use treen::chrono::Duration;

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |g, cx| g.open(Some(Component::DatePicker), w, cx));
        redraw(w, cx);
        let today = view.read(cx).examples.dates.today;
        let original = view.read(cx).examples.dates.pickers;
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
        let grid = w.focused(cx).unwrap();
        press("left", w, cx);
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.dates.pickers, original);
        press("escape", w, cx);
        let trigger = w.focused(cx).unwrap();
        assert!(!grid.is_focused(w));
        press("enter", w, cx);
        press("right", w, cx);
        press("space", w, cx);
        assert_eq!(view.read(cx).examples.dates.pickers, original);
        press("right", w, cx);
        press("enter", w, cx);
        assert_eq!(
            view.read(cx).examples.dates.pickers[1],
            Some(DateSelection::Range(
                today - Duration::days(5),
                today - Duration::days(4)
            ))
        );
        assert!(trigger.is_focused(w));
        click(preview(&view, 3, w, cx), w, cx);
        redraw(w, cx);
        press("right", w, cx);
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.dates.pickers[3], original[3]);
    })
    .unwrap();
}

#[test]
fn single_picker_and_presets_commit_to_their_own_fields() {
    use treen::DateSelection;
    use treen::chrono::Duration;
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |g, cx| g.open(Some(Component::DatePicker), w, cx));
        redraw(w, cx);
        let today = view.read(cx).examples.dates.today;
        assert_eq!(view.read(cx).examples.dates.pickers[0], None);
        let single = preview(&view, 0, w, cx);
        click(single, w, cx);
        redraw(w, cx);
        press("up", w, cx);
        press("enter", w, cx);
        assert_eq!(
            view.read(cx).examples.dates.pickers[0],
            Some(DateSelection::Day(today - Duration::days(7)))
        );
        click(single + point(px(106.), px(0.)), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.dates.pickers[0], None);
        let field = preview(&view, 2, w, cx);
        click(field, w, cx);
        redraw(w, cx);
        let grid = w.focused(cx).unwrap();
        press("tab", w, cx);
        assert!(!grid.is_focused(w));
        press("shift-tab", w, cx);
        assert!(grid.is_focused(w));
        press("tab", w, cx);
        press("enter", w, cx);
        assert_eq!(
            view.read(cx).examples.dates.pickers[2],
            Some(DateSelection::Range(today, today))
        );
        assert_eq!(
            view.read(cx).examples.dates.pickers[1],
            Some(DateSelection::Range(today - Duration::days(6), today))
        );
    })
    .unwrap();
}
