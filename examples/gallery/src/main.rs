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
use treen::theme::ActiveTheme as _;

rust_i18n::i18n!("locales", fallback = "en");

const TITLE: &str = "Treen Gallery";

fn tr(key: &str) -> SharedString {
    rust_i18n::t!(key).into_owned().into()
}

fn page_fonts(page: Component, cx: &App) -> (Font, Option<Font>) {
    let theme = cx.theme().font();
    let mut body = font(theme.family.clone());
    body.weight = theme.body().weight;
    body.features = theme.features.clone();
    // The Typography page opens with a code sample in its first viewport.
    let mono = (page == Component::Typography && theme.mono != theme.family).then(|| Font {
        family: theme.mono.clone(),
        ..body.clone()
    });
    (body, mono)
}

fn prewarm_first_window(initial: Option<Component>, cx: &mut App) {
    let Some(page) = initial.filter(|page| *page != Component::NumberInput) else {
        treen::prewarm_tabular_numbers(cx);
        return;
    };

    let (body, mono) = page_fonts(page, cx);
    let text_system = cx.text_system().clone();
    cx.background_spawn(async move {
        if let Some(mono) = mono {
            text_system.prewarm_fonts(&[body, mono]);
        } else {
            text_system.prewarm_fonts(&[body]);
        }
    })
    .detach();
}

fn main() {
    let initial = std::env::args().nth(1).and_then(|name| Component::from_title(&name));
    let app = treen::application().with_assets(assets::source());
    app.run(move |cx| {
        shell::apply_gallery_theme(treen::theme::ThemeAppearance::Light, cx);
        prewarm_first_window(initial, cx);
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
