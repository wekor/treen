//! Native entry point for Treen Gallery.

// GPUI 0.3's IntoElement derive uses absolute ::gpui paths for the types imported below.
extern crate self as gpui;

mod assets;
mod catalog;
pub mod pages;
mod shell;

use catalog::Component;
use shell::Gallery;
use treen::gpui::*;
use treen::rust_i18n;

rust_i18n::i18n!("locales", fallback = "en");

const TITLE: &str = "Treen Gallery";

fn tr(key: &str) -> SharedString {
    rust_i18n::t!(key).into_owned().into()
}

fn main() {
    let initial = std::env::args().nth(1).and_then(|name| {
        Component::ALL
            .iter()
            .copied()
            .find(|item| item.title().eq_ignore_ascii_case(&name))
    });
    let app = treen::application().with_assets(assets::source());
    app.run(move |cx| {
        shell::gallery_theme(treen::theme::ThemeAppearance::Light).install(cx);
        treen::set_locale("zh-CN", cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(1140.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(880.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITLE.into()),
                    appears_transparent: cfg!(target_os = "macos"),
                    ..Default::default()
                }),
                ..Default::default()
            },
            treen::init(move |window, cx| Gallery::new(initial, window, cx)),
        )
        .detach_and_log_err(cx);
    });
}
