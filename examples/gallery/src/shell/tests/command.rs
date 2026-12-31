use super::*;
use treen::gpui::Focusable as _;

#[test]
fn the_basic_command_search_does_not_filter_the_grouped_example() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Command), w, cx));
        redraw(w, cx);
        let command = view.read(cx).examples.inline_command.get().unwrap().clone();
        let input = command.read(cx).input().clone();
        w.focus(&input.read(cx).focus_handle(cx), cx);
        input.update(cx, |input, cx| input.replace_all(&crate::tr("palette.inbox"), w, cx));
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let examples = &view.read(cx).examples;
        let basic = examples.inline_command.get().unwrap().read(cx);
        let grouped = examples.grouped_command.get().unwrap().read(cx);
        assert_eq!(basic.highlighted(), Some(1));
        assert!(grouped.input().read(cx).value().is_empty());
        assert_eq!(grouped.highlighted(), Some(0));
        press("enter", w, cx);
        assert!(treen::notification_list(w, cx).is_some());
    })
    .unwrap();
}

#[test]
fn the_scrollable_example_uses_the_default_dialog_size_and_supports_wraparound() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Command), w, cx));
        redraw(w, cx);
        click(preview(&view, 4, w, cx), w, cx);
        redraw(w, cx);
        assert!(treen::has_dialog(w, cx));
        assert!(w.painted_quads().iter().any(|q| {
            q.background.as_solid() == Some(cx.theme().popover)
                && q.bounds.size.map(|n| px(n.as_f32() / w.scale_factor())) == size(px(384.), px(332.))
        }));
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        press("up", w, cx);
        press("enter", w, cx);
        assert!(!treen::has_dialog(w, cx));
    })
    .unwrap();
}

#[test]
fn the_wide_command_example_sets_the_dialog_width() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Command), w, cx));
        redraw(w, cx);
        click(preview(&view, 3, w, cx), w, cx);
        redraw(w, cx);
        let command = view.read(cx).examples.dialog_command.get().unwrap();
        let rows = command.read(cx).scroll().bounds();
        assert_eq!(rows.size.width + cx.theme().space().s4 * 2., px(520.));
    })
    .unwrap();
}

#[test]
fn the_command_dialog_filters_runs_a_command_and_closes() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Command), w, cx));
        redraw(w, cx);
        click(preview(&view, 2, w, cx), w, cx);
        redraw(w, cx);
        assert!(treen::has_dialog(w, cx));
    })
    .unwrap();
    let command = app
        .update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let command = view.read(cx).examples.dialog_command.get().unwrap().clone();
            let input = command.read(cx).input().clone();
            assert!(input.read(cx).focus_handle(cx).is_focused(w));
            input.update(cx, |input, cx| input.replace_all("docs", w, cx));
            command
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(command.read(cx).highlighted(), Some(1));
        press("enter", w, cx);
        assert!(!treen::has_dialog(w, cx));
    })
    .unwrap();
}
