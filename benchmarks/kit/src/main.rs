mod adapters;
mod scenes;

use gpui::*;

fn main() {
    let args = harness::args(|name| !matches!(name, "card" | "stepper_detail"));
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.activate(true);
            let options = harness::window_options(cx);
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    let scene = scenes::build(args.scene, window, cx);
                    harness::host(scene, args, window, cx)
                })
            })
            .detach_and_log_err(cx);
        });
}
