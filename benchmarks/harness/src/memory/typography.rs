//! Use each library's window root. In Kit it owns the text selection layer.
use gpui::*;
use std::{cell::Cell, rc::Rc};

type Label = fn(usize, SharedString, bool) -> AnyElement;

pub struct Page {
    rows: Vec<SharedString>,
    width: f32,
    selectable: bool,
    build: Label,
    visible: Rc<Cell<bool>>,
    renders: Rc<Cell<usize>>,
    focus: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let mut page = div()
            .id("typography")
            .track_focus(&self.focus)
            .w(px(self.width))
            .flex()
            .flex_col()
            .items_start()
            .font_family(".SystemUIFont")
            .text_size(px(14.))
            .line_height(relative(1.618));
        if self.visible.get() {
            page = page.children(
                self.rows
                    .iter()
                    .enumerate()
                    .map(|(id, text)| (self.build)(id, text.clone(), self.selectable)),
            );
        }
        page
    }
}

pub fn typography<V: Render + 'static>(
    lib: &str,
    init: fn(&mut App),
    root: fn(Page, &mut Window, &mut App) -> Entity<V>,
    body: Label,
    code: Label,
) -> Result<()> {
    super::header();
    // Keep every row visible even when commands wrap. Prepare all strings
    // before sampling so formatting is not counted as a component allocation.
    let commands: Vec<SharedString> = (0..16)
        .map(|i| format!("cargo test --package app_{i:02}").into())
        .collect();
    let paragraphs: Vec<SharedString> = (0..16)
        .map(|i| format!("右键可以复制或全选。Treen 20{i:02}").into())
        .collect();
    for (name, width, labels, build) in [
        ("empty", 440., &[][..], body),
        ("body", 440., &paragraphs, body),
        ("code", 440., &commands, code),
        ("code_narrow", 140., &commands, code),
    ] {
        for selectable in [false, true] {
            if labels.is_empty() && selectable {
                continue;
            }
            let mut app = HeadlessAppContext::new(gpui_platform::bench_text_system());
            app.update(init);
            let focus = app.update(|cx| cx.focus_handle());
            let visible = Rc::new(Cell::new(false));
            let renders = Rc::new(Cell::new(0));
            let page = Page {
                rows: labels.to_vec(),
                width,
                build,
                selectable,
                visible: visible.clone(),
                renders: renders.clone(),
                focus: focus.clone(),
            };
            let win = app
                .open_window(size(px(1200.), px(960.)), |w, cx| root(page, w, cx))?
                .into();
            app.simulate_window_scale_factor_change(win, 2.);
            app.update_window(win, |_, w, cx| focus.focus(w, cx))?;
            let suffix = if selectable { "_selectable" } else { "" };
            let result = super::sample(&format!("{lib}/{name}{suffix}"), |index| {
                visible.set(index.is_some());
                let before = renders.get();
                app.update_window(win, |_, w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx);
                    let scene = w.rendered_scene();
                    let has_text = !scene.monochrome_sprites.is_empty() || !scene.polychrome_sprites.is_empty();
                    assert_eq!(has_text, index.is_some() && !labels.is_empty());
                })?;
                app.run_until_parked();
                assert_eq!(renders.get() - before, 1, "expected one render per sample");
                Ok(())
            })?;
            if let Some(first) = labels.first() {
                // Input and clipboard work must stay outside the heap samples.
                visible.set(true);
                check_copy(&mut app, win, first, selectable)?;
            }
            println!("{result}");
        }
    }
    Ok(())
}

fn check_copy(app: &mut HeadlessAppContext, win: AnyWindowHandle, first: &str, selectable: bool) -> Result<()> {
    // Inside the first glyph, past the 4 px padding on inline code.
    let start = point(px(5.), px(10.));
    let end = point(px(80.), px(10.));
    app.update_window(win, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        w.simulate_mouse_move(start, cx);
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: start,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
    })?;
    app.update_window(win, |_, w, cx| {
        w.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: end,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: end,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
    })?;
    app.update_window(win, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        cx.write_to_clipboard(ClipboardItem::new_string("unset".into()));
        let key = if cx.platform_info().is_mac() { "cmd-c" } else { "ctrl-c" };
        w.dispatch_keystroke(Keystroke::parse_with_os(key, cx.platform_info().os).unwrap(), cx);
    })?;
    let text = app.update(|cx| cx.read_from_clipboard().unwrap().text().unwrap());
    if selectable {
        assert!(
            !text.is_empty() && text.len() < first.len() && first.starts_with(&text),
            "drag did not copy a prefix of {first:?}: {text:?}"
        );
    } else {
        assert_eq!(text, "unset");
    }
    Ok(())
}
