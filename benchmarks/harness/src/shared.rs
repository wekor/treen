//! Pages with the same layout and input across libraries.

use crate::{AVATARS, After, Host, LABELS, SELECT_ITEMS, Scene, content_center, hover, scroll};
use gpui::*;
use std::{cell::Cell, path::Path, rc::Rc};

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

/// Keep all three actions visible in both libraries, regardless of their default padding.
pub fn button_groups<E: IntoElement>(group: impl Fn(usize, [&'static str; 3]) -> E + 'static) -> Box<dyn Scene> {
    const COLUMNS: usize = 5;
    page(move |_| {
        div()
            .size_full()
            .flex()
            .flex_col()
            .children((0..crate::BUTTON_GROUPS).step_by(COLUMNS).map(|start| {
                let end = (start + COLUMNS).min(crate::BUTTON_GROUPS);
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_around()
                    .children((start..end).map(|id| group(id, ["Cut", "Copy", "Paste"])))
            }))
    })
}

/// Use the same unique text for the value and label in both select controls.
pub fn select_items() -> Vec<SharedString> {
    (0..SELECT_ITEMS).map(|i| format!("Item {i}").into()).collect()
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

/// Each library renders the last row through its custom item API. Checking the
/// depth keeps a missed keyboard event from producing a faster benchmark.
#[derive(Clone, Default)]
pub struct SubmenuDepth(Rc<Cell<usize>>);

impl SubmenuDepth {
    pub fn last_row(&self, depth: usize) -> AnyElement {
        self.0.set(self.0.get().max(depth));
        div()
            .child(format!("Command {}", crate::SUBMENU_ITEMS - 1))
            .into_any_element()
    }
}

pub fn submenu<V: Render + Focusable>(menu: Entity<V>, depth: SubmenuDepth) -> Box<dyn Scene> {
    Box::new(Submenu { menu, depth })
}

struct Submenu<V> {
    menu: Entity<V>,
    depth: SubmenuDepth,
}

impl<V: Render + Focusable> Scene for Submenu<V> {
    fn render(&mut self, _: usize, _: &mut Window, _: &mut Context<Host>) -> AnyElement {
        div()
            .absolute()
            .top(px(40.))
            .left(px(40.))
            .child(self.menu.clone())
            .into_any_element()
    }

    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.menu.focus_handle(cx).focus(window, cx);
        crate::key("down")
    }

    fn redraw(&self) -> bool {
        false
    }

    fn step(&mut self, frame: usize, _: &mut Window, _: &mut Context<Host>) -> After {
        // The first command of each level is a leaf. Move to the trigger,
        // enter, then retrace the same path to the first command of the root.
        const KEYS: [&str; 10] = [
            "down", "right", "down", "right", "down", "up", "left", "up", "left", "up",
        ];
        let phase = frame % KEYS.len();
        let visible = self.depth.0.replace(0);
        if phase == 5 {
            assert_eq!(visible, 3, "third level did not render at frame {frame}");
        } else if phase == 0 && frame > 0 {
            assert_eq!(visible, 1, "failed to return to the root at frame {frame}");
        }
        crate::key(KEYS[phase])
    }
}
