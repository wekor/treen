//! Compare fill and target costs with the same data, axis range and plot area.

#[path = "chart/board.rs"]
mod board;
mod support;

use board::{SCENES, Scene};
use gpui::*;
use std::sync::Arc;

struct Board {
    scene: Scene,
    frame: usize,
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        self.frame += 1;
        board::bars(self.scene, frame, cx)
    }
}

fn main() -> Result<()> {
    for scene in SCENES {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(treen_theme::init);
        let window = app.open_window(size(px(1200.), px(960.)), |_, cx| cx.new(|_| Board { scene, frame: 0 }))?;
        support::redraw(&mut app, window.into(), format_args!("Bar chart, {scene:?}"))?;
    }
    Ok(())
}
