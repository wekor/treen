//! Caption controls for custom Windows title bars and client-decorated windows.

use crate::{ActiveTheme as _, Icon, IconName, Sizable as _, tr};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

/// Height of the caption strip drawn by [`title_bar`].
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);

pub(super) fn caption_height(window: &Window) -> Pixels {
    let custom = cfg!(target_os = "windows") || matches!(window.window_decorations(), Decorations::Client { .. });
    if custom && !window.is_fullscreen() {
        TITLE_BAR_HEIGHT
    } else {
        px(0.)
    }
}

/// Draw caption controls with a draggable region starting at `drag_from`.
///
/// Use this with a custom Windows title bar. On Linux the compositor decides
/// whether the client needs to draw controls. The close button removes the window.
pub fn title_bar(drag_from: Pixels, window: &Window, cx: &App) -> Option<AnyElement> {
    if caption_height(window) == px(0.) {
        return None;
    }
    let mut controls = window.window_controls();
    controls.minimize &= window.is_minimizable();
    controls.maximize &= window.is_resizable();
    Some(caption(drag_from, window.is_maximized(), controls, cx).into_any_element())
}

fn caption(drag_from: Pixels, maximized: bool, controls: WindowControls, cx: &App) -> Div {
    let region = |id: &'static str, area: WindowControlArea| {
        let region = div().id(id).h_full();
        // Windows handles non-client input itself. Wayland forwards it to the app.
        if cfg!(target_os = "windows") {
            return region.window_control_area(area);
        }
        match area {
            WindowControlArea::Drag => region.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                if event.click_count == 2 && controls.maximize {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            }),
            WindowControlArea::Min => region.on_click(|_, window, _| window.minimize_window()),
            WindowControlArea::Max => region.on_click(|_, window, _| window.zoom_window()),
            WindowControlArea::Close => region.on_click(|_, window, _| window.remove_window()),
        }
    };
    // Reserve the destructive treatment for the close button.
    let (fg, hover) = (cx.theme().foreground, cx.theme().secondary_hover());
    let (close_bg, close_fg) = (cx.theme().destructive, cx.theme().destructive_foreground);
    let control = |id: &'static str, icon: IconName, area: WindowControlArea, label: &'static str| {
        let close = matches!(area, WindowControlArea::Close);
        region(id, area)
            .role(Role::Button)
            .aria_label(tr(label))
            .w(px(46.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(fg)
            .hover(move |s| {
                if close {
                    s.bg(close_bg).text_color(close_fg)
                } else {
                    s.bg(hover)
                }
            })
            .child(Icon::new(icon).small())
    };
    let (icon, label) = if maximized {
        (IconName::WindowRestore, "window.restore")
    } else {
        (IconName::WindowMaximize, "window.maximize")
    };
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(TITLE_BAR_HEIGHT)
        .flex()
        .child(div().w(drag_from).flex_none())
        .child(region("window-drag", WindowControlArea::Drag).flex_1())
        .when(controls.minimize, |bar| {
            bar.child(control(
                "window-min",
                IconName::WindowMinimize,
                WindowControlArea::Min,
                "window.minimize",
            ))
        })
        .when(controls.maximize, |bar| {
            bar.child(control("window-max", icon, WindowControlArea::Max, label))
        })
        .child(control(
            "window-close",
            IconName::WindowClose,
            WindowControlArea::Close,
            "window.close",
        ))
}

#[cfg(test)]
mod tests {
    use super::caption;
    use crate::{
        tests::{accessibility_nodes, themed_app},
        tr,
    };
    use gpui::{Context, IntoElement, Render, Window};

    struct Caption(bool);

    impl Render for Caption {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            caption(gpui::px(0.), self.0, Default::default(), cx)
        }
    }

    #[test]
    fn caption_follows_window_decorations_and_fullscreen() {
        use super::{TITLE_BAR_HEIGHT, caption_height, title_bar};
        use gpui::{Decorations, px};

        let mut app = themed_app();
        let cx = app.add_empty_window();
        let handle = cx.update(|window, cx| {
            assert_eq!(title_bar(px(0.), window, cx).is_some(), cfg!(target_os = "windows"));
            window.window_handle()
        });
        cx.simulate_window_decorations_change(
            handle,
            Decorations::Client {
                tiling: Default::default(),
            },
        );
        cx.update(|window, cx| {
            assert_eq!(caption_height(window), TITLE_BAR_HEIGHT);
            assert!(title_bar(px(0.), window, cx).is_some());
            window.toggle_fullscreen();
            assert_eq!(caption_height(window), px(0.));
            assert!(title_bar(px(0.), window, cx).is_none());
        });
    }

    #[test]
    fn caption_buttons_announce_the_available_window_action() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Caption(false));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        for (maximized, middle) in [(false, "window.maximize"), (true, "window.restore")] {
            cx.update(|w, cx| {
                view.update(cx, |view, cx| {
                    view.0 = maximized;
                    cx.notify();
                });
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                let labels: Vec<_> = nodes
                    .values()
                    .map(|node| &node["aria"])
                    .filter(|node| node["role"] == "Button")
                    .map(|node| node["label"].as_str().unwrap())
                    .collect();
                assert_eq!(labels.len(), 3);
                for key in ["window.minimize", middle, "window.close"] {
                    assert_ne!(tr(key), key, "missing translation for {key}");
                    assert!(labels.contains(&tr(key)), "missing {key}");
                }
            });
        }
    }
}
