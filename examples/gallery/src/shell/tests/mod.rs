//! Shared headless window and input helpers for gallery tests.

mod command;
mod controls;
mod date_picker;
mod input;
mod menus;
mod navigation;
mod scrolling;
mod select;
mod tooltip;
mod tree;
mod workflows;

use super::{Component, Gallery};
use serde_json::Value;
use std::sync::Arc;
use treen::gpui::{
    self, AnyWindowHandle, App, Entity, HeadlessAppContext, InputEvent as _, MouseButton, MouseDownEvent, MouseUpEvent,
    NoopTextSystem, Pixels, Point, Size, TestAppContext, VisualTestContext, Window, point, px, size,
};
use treen::theme;
use treen::theme::ActiveTheme as _;

fn app() -> TestAppContext {
    let app = TestAppContext::single();
    app.update(|cx| {
        theme::init(cx);
        treen::base::bind_keys(cx);
    });
    app
}

fn nodes(cx: &mut VisualTestContext) -> Vec<Value> {
    cx.update(|w, cx| {
        redraw(w, cx);
        let tree: Value = serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
        tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .map(|n| n["aria"].clone())
            .collect()
    })
}

fn open_gallery(size: Size<Pixels>) -> (HeadlessAppContext, treen::WindowHandle<Gallery>) {
    let mut app =
        HeadlessAppContext::with_asset_source(Arc::new(NoopTextSystem::new()), Arc::new(crate::assets::source()));
    app.update(|cx| super::apply_gallery_theme(theme::ThemeAppearance::Light, cx));
    let window = app
        .open_window(size, treen::init(|w, cx| Gallery::new(None, w, cx)))
        .unwrap();
    app.update_window(window.into(), |_, w, cx| redraw(w, cx)).unwrap();
    (app, window)
}

fn gallery(size: Size<Pixels>) -> (HeadlessAppContext, AnyWindowHandle, Entity<Gallery>) {
    let (app, window) = open_gallery(size);
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    (app, window.into(), view)
}

fn redraw(w: &mut Window, cx: &mut App) {
    w.refresh();
    w.draw(cx).clear(cx);
}

fn button_bounds(fill: gpui::Hsla, w: &Window, cx: &App) -> gpui::Bounds<Pixels> {
    let scale = w.scale_factor();
    let height = cx.theme().controls().md.height;
    w.painted_quads()
        .into_iter()
        .filter(|quad| quad.background.as_solid() == Some(fill))
        .map(|quad| quad.bounds.map(|p| px(p.as_f32() / scale)))
        .find(|bounds| bounds.size.height == height)
        .expect("button with the expected fill")
}

fn press(key: &str, w: &mut Window, cx: &mut App) {
    let keystroke = gpui::Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
    w.dispatch_keystroke(keystroke.clone(), cx);
    w.dispatch_event(gpui::KeyUpEvent { keystroke }.to_platform_input(), cx);
    redraw(w, cx);
}

// The header comes first. Usage follows the first live example.
fn preview(view: &Entity<Gallery>, index: usize, w: &mut Window, cx: &mut App) -> Point<Pixels> {
    let item = if index == 0 { 1 } else { index + 2 };
    preview_item(view, item, w, cx)
}

fn preview_item(view: &Entity<Gallery>, item: usize, w: &mut Window, cx: &mut App) -> Point<Pixels> {
    let scroll = view.read(cx).detail.clone();
    scroll.scroll_to_item(item);
    redraw(w, cx);
    let section = scroll.bounds_for_item(item).expect("example section");
    // The preview starts after the tab bar and its gap.
    let toolbar = cx.theme().controls().sm.height + cx.theme().space().s12;
    let center = section.center() + scroll.offset() + point(px(0.), toolbar / 2.);
    assert!(scroll.bounds().contains(&center), "item {item} is outside the viewport");
    center
}

fn click(position: Point<Pixels>, w: &mut Window, cx: &mut App) {
    click_with(MouseButton::Left, position, w, cx);
}

fn click_with(button: MouseButton, position: Point<Pixels>, w: &mut Window, cx: &mut App) {
    click_times(button, position, 1, w, cx);
}

fn click_times(button: MouseButton, position: Point<Pixels>, click_count: usize, w: &mut Window, cx: &mut App) {
    w.dispatch_event(
        MouseDownEvent {
            button,
            position,
            click_count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        MouseUpEvent {
            button,
            position,
            click_count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}
