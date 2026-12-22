//! Steady-state CPU redraw of 16 accordions, without input, text shaping or GPU presentation.

mod support;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{hint::black_box, sync::Arc};
use treen_theme::ActiveTheme as _;
use treen_ui::{Accordion, AccordionItem, LayoutDirection, Sizable as _};

struct Grid {
    multiple: bool,
    styled: bool,
}

impl Grid {
    fn group(&self, id: usize, cx: &App) -> Accordion {
        let mut group = Accordion::new(id)
            .multiple(self.multiple)
            .when(self.styled, |g| g.bordered(true).small());
        for (index, title) in ["One", "Two", "Three"].into_iter().enumerate() {
            group = group.item(
                AccordionItem::new(title, title)
                    .open(index == 0 || self.multiple)
                    .when(self.styled, |item| {
                        let t = cx.theme();
                        item.bg(t.muted)
                            .rounded_md()
                            .title_style(|s| s.text_color(t.foreground))
                            .hover(|s| s.bg(t.secondary_hover()))
                            .content_style(|s| s.p_2().text_sm())
                    })
                    .child("Content"),
            );
        }
        group.on_change(|keys, _, _| {
            black_box(keys);
        })
    }
}

impl Render for Grid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().children((0..4).map(|row| {
            div()
                .id(("row", row))
                .flex()
                .children((0..4).map(|col| div().w(px(260.)).h(px(300.)).child(self.group(row * 4 + col, cx))))
        }))
    }
}

fn main() -> Result<()> {
    for (multiple, styled) in [(false, false), (true, false), (false, true), (true, true)] {
        let open = if multiple { 3 } else { 1 };
        let mode = if styled { "small, styled, RTL" } else { "default" };
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(treen_theme::init);
        if styled {
            app.update(|cx| LayoutDirection::Rtl.set_global(cx));
        }
        let window = app.open_window(size(px(1200.), px(1280.)), |_, cx| {
            cx.new(|_| Grid { multiple, styled })
        })?;
        support::redraw(
            &mut app,
            window.into(),
            format_args!("16 accordions, {mode}, {open} open per group"),
        )?;
    }
    Ok(())
}
