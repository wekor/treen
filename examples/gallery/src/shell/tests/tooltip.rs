use super::*;
use std::time::Duration;
use treen::gpui::Modifiers;

fn with_tooltips(run: impl FnOnce(&Entity<Gallery>, &mut VisualTestContext)) {
    let app = app();
    let window = app.update(|cx| {
        cx.open_window(
            gpui::WindowOptions::default(),
            treen::init(|w, cx| Gallery::new(Some(Component::Tooltip), w, cx)),
        )
    });
    let window = app.foreground_executor().block_test(window).unwrap();
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    let cx = &mut VisualTestContext::from_window(window.into(), &app);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        redraw(w, cx);
    });
    run(&view, cx);
}

fn hint(cx: &mut VisualTestContext) -> Option<String> {
    let tree = nodes(cx);
    let mut hints = tree.iter().filter(|n| n["role"] == "Tooltip");
    let label = hints.next().map(|n| n["label"].as_str().unwrap().to_owned());
    assert!(hints.next().is_none());
    label
}

fn hover(cx: &mut VisualTestContext, position: Point<Pixels>, ms: u64) {
    cx.simulate_mouse_move(position, None, Modifiers::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

fn section(title: &str) -> usize {
    Component::Tooltip
        .variants()
        .iter()
        .position(|v| v.title == title)
        .unwrap()
}

#[test]
fn tooltip_follows_the_pointer_and_keyboard_focus_across_adjacent_buttons() {
    with_tooltips(|view, cx| {
        let index = section("examples.hover_group");
        let (center, step) = cx.update(|w, cx| {
            (
                preview(view, index, w, cx),
                point(cx.theme().controls().md.height, px(0.)),
            )
        });
        for (position, expected) in [
            (center - step, Some("alignment.left")),
            (center, Some("alignment.center")),
            (center + step, Some("alignment.right")),
            (center + step + step, None),
        ] {
            hover(cx, position, 16);
            assert_eq!(hint(cx).as_deref(), expected.map(crate::tr).as_deref());
        }
        cx.update(|w, cx| {
            let scroll = &view.read(cx).detail;
            let toolbar = scroll.bounds_for_item(index + 2).unwrap() + scroll.offset();
            click(point(toolbar.right() - px(118.), toolbar.top() + px(14.)), w, cx);
            redraw(w, cx);
            // From the Preview tab, move past Copy to the three alignment buttons.
            press("tab", w, cx);
        });
        for key in ["alignment.left", "alignment.center", "alignment.right"] {
            cx.update(|w, cx| press("tab", w, cx));
            assert_eq!(hint(cx).as_deref(), Some(crate::tr(key).as_ref()));
        }
        cx.update(|w, cx| press("escape", w, cx));
        assert_eq!(hint(cx), None);
    });
}

#[test]
fn delays_apply_only_to_the_first_hint_then_resume_after_exit() {
    with_tooltips(|view, cx| {
        let (buttons, gap) = cx.update(|w, cx| {
            let center = preview(view, section("examples.tooltip_delay"), w, cx);
            let mut bounds = w
                .painted_quads()
                .into_iter()
                .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
                .filter(|b| {
                    b.size.height == cx.theme().controls().md.height
                        && (b.center().y - center.y).abs() < px(2.)
                        && (b.center().x - center.x).abs() < px(180.)
                })
                .collect::<Vec<_>>();
            bounds.sort_by(|a, b| a.left().partial_cmp(&b.left()).unwrap());
            bounds.dedup();
            assert_eq!(bounds.len(), 3, "{bounds:?}");
            let gap = point((bounds[0].right() + bounds[1].left()) / 2., center.y);
            ([bounds[0].center(), bounds[1].center(), bounds[2].center()], gap)
        });
        let [immediate, normal, slow] = buttons;
        let outside = slow + point(px(140.), px(0.));
        hover(cx, slow, 900);
        assert_eq!(hint(cx), None);
        hover(cx, normal, 400);
        assert_eq!(hint(cx), None);
        hover(cx, normal, 150);
        let default = hint(cx).unwrap();
        hover(cx, gap, 140);
        assert_eq!(hint(cx).as_ref(), Some(&default));
        hover(cx, immediate, 16);
        let first = hint(cx).unwrap();
        assert_ne!(first, default);
        hover(cx, normal, 16);
        assert_eq!(hint(cx).as_ref(), Some(&default));
        hover(cx, slow, 16);
        let last = hint(cx).unwrap();
        assert_ne!(last, default);
        hover(cx, outside, 350);
        assert_eq!(hint(cx), None);
        hover(cx, slow, 900);
        assert_eq!(hint(cx), None);
        hover(cx, slow, 150);
        assert_eq!(hint(cx).as_ref(), Some(&last));
        hover(cx, outside, 350);
        hover(cx, immediate, 16);
        assert_eq!(hint(cx).as_ref(), Some(&first));
    });
}

#[test]
fn previewing_a_link_only_opens_the_destination_on_activation() {
    with_tooltips(|view, cx| {
        let url = "https://docs.rs/gpui";
        let link = cx.update(|w, cx| preview(view, section("examples.tooltip_link"), w, cx));
        hover(cx, link, 550);
        assert_eq!(hint(cx).as_deref(), Some(url));
        assert!(cx.opened_url().is_none());
        cx.simulate_click(link, Modifiers::default());
        assert_eq!(cx.opened_url().as_deref(), Some(url));
    });
}

#[test]
fn hints_leave_form_controls_interactive_and_report_the_active_shortcut() {
    with_tooltips(|view, cx| {
        let toggled = |cx: &mut VisualTestContext, label: &str| {
            let label = crate::tr(label);
            nodes(cx)
                .iter()
                .find(|n| n["label"] == label.as_ref())
                .and_then(|n| n["toggled"].as_str())
                .unwrap()
                .to_owned()
        };
        for (title, label, key, dx) in [
            ("names.checkbox", "hints.remember", "hints.remember_hint", 0.),
            ("names.radio", "video", "video_hint", 32.),
            ("names.switch", "auto_sync", "sync_on", 0.),
        ] {
            let at = cx.update(|w, cx| preview(view, section(title), w, cx)) + point(px(dx), px(0.));
            hover(cx, at, 600);
            assert_eq!(hint(cx).as_deref(), Some(crate::tr(key).as_ref()));
            let initial = toggled(cx, label);
            cx.simulate_click(at, Modifiers::default());
            assert_ne!(toggled(cx, label), initial);
            cx.update(|w, cx| press(if title == "names.radio" { "left" } else { "space" }, w, cx));
            assert_eq!(toggled(cx, label), initial);
        }
        let field = cx.update(|w, cx| preview(view, section("examples.shortcut"), w, cx));
        hover(cx, field, 600);
        let shortcut = hint(cx).unwrap();
        assert!(shortcut.starts_with(crate::tr("hints.select_all").as_ref()));
        assert!(shortcut.contains('A'));
        assert!(shortcut.ends_with(crate::tr("hints.replace").as_ref()));
        cx.simulate_click(field, Modifiers::default());
        cx.update(|w, cx| {
            let mac = cx.platform_info().is_mac();
            press(if mac { "cmd-a" } else { "ctrl-a" }, w, cx);
            press(if mac { "cmd-c" } else { "ctrl-c" }, w, cx);
            assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("notes.md"));
        });
    });
}

#[test]
fn plain_detailed_and_disabled_buttons_share_the_open_tooltip() {
    with_tooltips(|view, cx| {
        let center = cx.update(|w, cx| preview(view, section("examples.tooltip_buttons"), w, cx));
        hover(cx, center - point(px(50.), px(0.)), 550);
        assert_eq!(hint(cx).as_deref(), Some(crate::tr("hints.upload").as_ref()));
        hover(cx, center, 16);
        let detail = format!("{}\n{}", crate::tr("file_info"), crate::tr("hints.upload_types"));
        assert_eq!(hint(cx), Some(detail));
        hover(cx, center + point(px(50.), px(0.)), 16);
        assert_eq!(hint(cx).as_deref(), Some(crate::tr("hints.share").as_ref()));
    });
}
