mod adapters;
mod scenes;

use gpui::*;
use harness::Host;

fn main() {
    let args = harness::args(|_| true);
    gpui_platform::application().run(move |cx| {
        cx.activate(true);
        let options = harness::window_options(cx);
        cx.open_window(
            options,
            treen_ui::init(move |window, cx: &mut Context<Host>| {
                let scene = scenes::build(args.scene, window, cx);
                harness::host(scene, args, window, cx)
            }),
        )
        .detach_and_log_err(cx);
    });
}
