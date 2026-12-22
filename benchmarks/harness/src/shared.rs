//! Pages with the same layout and input across libraries.

use crate::{AVATARS, After, Host, LABELS, Scene, content_center, hover, scroll};
use gpui::*;
use std::path::Path;

pub fn page(render: impl Fn(&App) -> Div + 'static) -> Box<dyn Scene> {
    struct Page<F>(F);

    impl<F: Fn(&App) -> Div + 'static> Scene for Page<F> {
        fn render(&mut self, _: usize, _: &mut Window, cx: &mut Context<Host>) -> AnyElement {
            (self.0)(cx).into_any_element()
        }
    }

    Box::new(Page(render))
}

fn wrap() -> Div {
    div()
        .size_full()
        .overflow_hidden()
        .p_4()
        .flex()
        .flex_wrap()
        .content_start()
        .gap_2()
}

pub fn labels<E: IntoElement>(label: impl Fn(String) -> E + 'static) -> Box<dyn Scene> {
    page(move |_| wrap().children((0..LABELS).map(|i| label(format!("Label {i}")))))
}

pub fn images<E: IntoElement>(make: impl Fn(ImageSource) -> E + 'static) -> Box<dyn Scene> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gallery/assets/dawn.png");
    assert!(path.is_file(), "missing Gallery image at {}", path.display());
    let image = ImageSource::from(path);
    page(move |_| wrap().children((0..AVATARS).map(|_| make(image.clone()))))
}

pub fn scrollbar(render: fn(Stateful<Div>, &ScrollHandle, &mut Window, &mut App) -> Div) -> Box<dyn Scene> {
    Box::new(Scrolling {
        render,
        scroll: ScrollHandle::new(),
    })
}

struct Scrolling {
    render: fn(Stateful<Div>, &ScrollHandle, &mut Window, &mut App) -> Div,
    scroll: ScrollHandle,
}

impl Scene for Scrolling {
    fn setup(&mut self, _: &mut Window, _: &mut Context<Host>) -> After {
        hover(content_center())
    }

    fn redraw(&self) -> bool {
        false
    }

    fn step(&mut self, frame: usize, _: &mut Window, _: &mut Context<Host>) -> After {
        if frame == 30 || frame == 200 {
            assert!(self.scroll.offset().y < px(-(frame as f32) * 10.), "no scroll");
        }
        scroll()
    }

    fn render(&mut self, _: usize, window: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        let viewport = div()
            .id("scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(div().h(px(32000.)).w_full().flex_none().bg(rgb(0x425264)));
        (self.render)(viewport, &self.scroll, window, cx).into_any_element()
    }
}
