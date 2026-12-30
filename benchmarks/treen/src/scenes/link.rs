use gpui::{prelude::FluentBuilder as _, *};
use harness::{Host, LINKS, Scene};
use treen_ui::Link;

pub fn new(active: bool) -> Box<dyn Scene> {
    Box::new(Links(active))
}

struct Links(bool);

impl Scene for Links {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..LINKS).map(|i| {
                Link::new(("link", i))
                    .label(format!("Link {i}"))
                    .when(self.0, |link| link.href("https://example.invalid"))
            }))
            .into_any_element()
    }
}

// Inspecting actual shadow primitives requires GPUI's bench-support feature.
#[cfg(all(test, feature = "hover"))]
mod tests {
    use gpui::{
        App, Context, HeadlessAppContext, IntoElement, NoopTextSystem, ParentElement, Render, Styled, Window, div,
        point, px, size,
    };
    use treen_ui::Link;

    #[test]
    fn only_the_keyboard_focused_link_paints_a_ring() {
        struct Pair;

        impl Render for Pair {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().flex().children(["One", "Two"].map(|id| Link::new(id).label(id)))
            }
        }

        let mut app = HeadlessAppContext::new(std::sync::Arc::new(NoopTextSystem::new()));
        let window = app
            .open_window(size(px(480.), px(160.)), treen_ui::init(|_, _| Pair))
            .unwrap();
        app.update_window(window.into(), |_, w, cx| {
            let rings = |w: &mut Window, cx: &mut App| {
                w.draw(cx).clear(cx);
                w.rendered_scene().shadows.len()
            };
            w.blur(cx);
            assert_eq!(rings(w, cx), 0);
            harness::key("tab").unwrap()(w, cx);
            assert_eq!(rings(w, cx), 1);
            w.simulate_mouse_move(point(px(400.), px(100.)), cx);
            assert_eq!(rings(w, cx), 0);
            harness::key("tab").unwrap()(w, cx);
            assert_eq!(rings(w, cx), 1);
            w.blur(cx);
            assert_eq!(rings(w, cx), 0);
        })
        .unwrap();
    }
}
