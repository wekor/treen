mod adapters;
mod popups;
mod scenes;
use gpui::*;
use harness::Host;
use std::{borrow::Cow, path::Path};

struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(icon) = path.strip_prefix("icons/") else {
            return Ok(None);
        };
        if !icon.ends_with(".svg") || icon.contains('/') {
            return Ok(None);
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/zed-ea378e1/assets");
        Ok(Some(Cow::Owned(
            std::fs::read(root.join(path)).inspect_err(|err| eprintln!("{path}: {err}"))?,
        )))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

fn main() {
    let args = harness::args(scenes::supports);
    gpui_platform::application().with_assets(Assets).run(move |cx| {
        theme::set_theme_settings_provider(Box::new(Fonts(font(".SystemUIFont"), font("Menlo"))), cx);
        theme::init(theme::LoadThemes::JustBase, cx);
        cx.activate(true);
        cx.open_window(harness::window_options(cx), move |window, cx| {
            cx.new(|cx: &mut Context<Host>| {
                let scene = scenes::build(args.scene, window, cx);
                harness::host(scene, args, window, cx)
            })
        })
        .detach_and_log_err(cx);
    });
}

struct Fonts(Font, Font);

impl theme::ThemeSettingsProvider for Fonts {
    fn ui_font<'a>(&'a self, _: &'a App) -> &'a Font {
        &self.0
    }
    fn buffer_font<'a>(&'a self, _: &'a App) -> &'a Font {
        &self.1
    }
    fn ui_font_size(&self, _: &App) -> Pixels {
        px(16.)
    }
    fn buffer_font_size(&self, _: &App) -> Pixels {
        px(15.)
    }
    fn ui_density(&self, _: &App) -> theme::UiDensity {
        theme::UiDensity::Default
    }
}
