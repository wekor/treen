//! Steady-state card redraw with identical bounds and content across modes.

mod support;

use gpui::*;
use std::sync::Arc;
use treen_theme::ActiveTheme as _;
use treen_ui::{Card, soft_shadow};

#[derive(Debug, Clone, Copy)]
enum Scene {
    Plain,
    Cover,
    Shadow,
    Clickable,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().children((0..10usize).map(|row| {
            div().flex().children((0..10usize).map(|col| {
                let card = Card::new()
                    .id(("card", row * 10 + col))
                    .w(px(200.))
                    .h(px(160.))
                    .title("Project")
                    .description("Updated today");
                match self {
                    Scene::Plain => card,
                    Scene::Cover => card.cover(div().h(px(32.)).bg(cx.theme().muted)),
                    Scene::Shadow => card.shadow(soft_shadow(cx)),
                    Scene::Clickable => card.on_click(|_, _, _| {}),
                }
            }))
        }))
    }
}

fn main() -> Result<()> {
    for scene in [Scene::Plain, Scene::Cover, Scene::Shadow, Scene::Clickable] {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(treen_theme::init);
        let window = app.open_window(size(px(2000.), px(1600.)), |_, cx| cx.new(|_| scene))?;
        support::redraw(&mut app, window.into(), format_args!("100 cards, {scene:?}"))?;
    }
    Ok(())
}
