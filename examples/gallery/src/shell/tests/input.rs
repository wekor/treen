use super::*;

#[test]
fn editors_are_created_for_live_examples_and_keep_drafts_across_navigation() {
    let mut app =
        HeadlessAppContext::with_asset_source(Arc::new(NoopTextSystem::new()), Arc::new(crate::assets::source()));
    let handle = app
        .open_window(
            size(px(1140.), px(780.)),
            treen::init(|w, cx| Gallery::new(Some(Component::Button), w, cx)),
        )
        .unwrap();
    let view = handle.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(handle.into(), |_, w, cx| {
        redraw(w, cx);
        let examples = &view.read(cx).examples;
        assert!(examples.inputs.iter().all(|field| field.get().is_none()));
        assert!(examples.numbers.iter().all(|field| field.get().is_none()));
        assert!(examples.areas.iter().all(|field| field.get().is_none()));
        assert!(examples.select.iter().all(|field| field.get().is_none()));
        assert!(examples.icons.get().is_none());
        assert!(examples.inline_command.get().is_none());
        assert!(examples.grouped_command.get().is_none());
        view.update(cx, |gallery, cx| {
            gallery.open(Some(Component::Input), w, cx);
            gallery.code_sections.insert(0);
        });
        redraw(w, cx);
        let fields = &view.read(cx).examples.inputs;
        assert!(fields[0].get().is_none());
        assert!(fields[1].get().is_some());
        view.update(cx, |gallery, cx| {
            gallery.code_sections.remove(&0);
            cx.notify();
        });
        redraw(w, cx);
        let field = view.read(cx).examples.inputs[0].get().unwrap().clone();
        field.update(cx, |s, cx| s.replace_all("draft", w, cx));
        view.update(cx, |gallery, cx| {
            gallery.code_sections.insert(0);
            cx.notify();
        });
        redraw(w, cx);
        for page in [Component::Button, Component::Input] {
            view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
            redraw(w, cx);
        }
        let restored = view.read(cx).examples.inputs[0].get().unwrap();
        assert_eq!(restored, &field);
        assert_eq!(restored.read(cx).value(), "draft");
    })
    .unwrap();
}

#[test]
fn mounted_input_handles_typing_selection_undo_and_composition_before_search() {
    use treen::gpui::EntityInputHandler as _;
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Input), w, cx));
        redraw(w, cx);
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
        let fields = view
            .read(cx)
            .examples
            .inputs
            .each_ref()
            .map(|slot| slot.get().unwrap().clone());
        let input = &fields[0];
        assert!(!fields[3].read(cx).is_editable());
        assert!(fields[4].read(cx).is_masked());
        press("a", w, cx);
        press("b", w, cx);
        assert_eq!(input.read(cx).value(), "ab");
        press("shift-left", w, cx);
        press("x", w, cx);
        assert_eq!(input.read(cx).value(), "ax");
        let undo = if cx.platform_info().is_mac() { "cmd-z" } else { "ctrl-z" };
        press(undo, w, cx);
        assert_eq!(input.read(cx).value(), "ab");
        press("right", w, cx);
        input.update(cx, |s, cx| s.replace_text_in_range(None, "👩‍💻", w, cx));
        press("backspace", w, cx);
        assert_eq!(input.read(cx).value(), "ab");
        let search = view.read(cx).search.clone();
        search.update(cx, |s, cx| {
            s.focus(w, cx);
            s.replace_and_mark_text_in_range(None, "alert", Some(5..5), w, cx);
        });
        redraw(w, cx);
        press("enter", w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        assert_eq!(view.read(cx).page, Some(Component::Input));
        assert_eq!(view.read(cx).filtered, Component::ALL);
        let search = view.read(cx).search.clone();
        assert!(search.read(cx).is_composing());
        press("escape", w, cx);
        assert!(!search.read(cx).is_composing());
        assert!(search.read(cx).value().is_empty());
        search.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "alert", None, w, cx);
            s.unmark_text(w, cx);
        });
    })
    .unwrap();
    app.update(|cx| assert_eq!(view.read(cx).filtered, [Component::Alert, Component::AlertDialog]));
}

#[test]
fn textarea_handles_line_breaks_navigation_and_native_selection_geometry() {
    use treen::gpui::{Bounds, EntityInputHandler as _};
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Textarea), w, cx));
        redraw(w, cx);
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
        let areas = view
            .read(cx)
            .examples
            .areas
            .each_ref()
            .map(|slot| slot.get().unwrap().clone());
        assert!(!areas[3].read(cx).is_editable());
        let input = &areas[0];
        press("a", w, cx);
        press("enter", w, cx);
        press("b", w, cx);
        assert_eq!(input.read(cx).value(), "a\nb");
        input.update(cx, |s, cx| {
            let rects = s.selection_bounds_for_range(0..3, Bounds::default(), w, cx);
            assert_eq!(rects.len(), 2);
            assert!(rects[0].bottom() <= rects[1].top());
            let start = s.bounds_for_range(2..2, Bounds::default(), w, cx).unwrap();
            assert_eq!(start.top(), rects[1].top());
            assert_eq!(s.character_index_for_point(start.origin, w, cx), Some(2));
        });
        press("up", w, cx);
        press("end", w, cx);
        press("x", w, cx);
        assert_eq!(input.read(cx).value(), "ax\nb");
    })
    .unwrap();
}

#[test]
fn number_input_shares_limits_between_buttons_keyboard_and_blur() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, _| w.activate_window()).unwrap();
    app.advance_clock(std::time::Duration::from_millis(16));
    app.update_window(handle, |_, w, cx| {
        assert!(w.is_window_active());
        view.update(cx, |gallery, cx| gallery.open(Some(Component::NumberInput), w, cx));
        redraw(w, cx);
    })
    .unwrap();
    // GPUI activates a newly mounted editor's focus listeners after the update.
    app.update_window(handle, |_, w, cx| {
        let numbers = view
            .read(cx)
            .examples
            .numbers
            .each_ref()
            .map(|slot| slot.get().unwrap().clone());
        let first = preview(&view, 0, w, cx);
        assert_eq!(numbers[0].read(cx).numeric_value(), None);
        let button_offset = px(336. / 2. - 14.);
        click(first + point(button_offset, px(0.)), w, cx);
        redraw(w, cx);
        assert_eq!(numbers[0].read(cx).value(), "1");
        press("down", w, cx);
        assert_eq!(numbers[0].read(cx).value(), "0");
        click(preview(&view, 1, w, cx), w, cx);
        redraw(w, cx);
        press("up", w, cx);
        assert_eq!(numbers[1].read(cx).value(), "1.6");
        click(preview(&view, 2, w, cx), w, cx);
        redraw(w, cx);
        press("up", w, cx);
        assert_eq!(numbers[2].read(cx).value(), "10");
        numbers[2].update(cx, |s, cx| s.replace_all("99", w, cx));
        assert_eq!(numbers[2].read(cx).value(), "99");
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
        assert!(!numbers[3].read(cx).is_editable());
    })
    .unwrap();
    app.update(|cx| assert_eq!(view.read(cx).examples.numbers[2].get().unwrap().read(cx).value(), "10"));
}
