//! GPUI handles timing, placement and dismissal. Tooltips display a label or lazily built content
//! in a non-interactive, accessible surface.

use crate::ActiveTheme as _;
use gpui::*;

/// Limit text tooltips to a readable line length.
const MAX_WIDTH: Pixels = px(320.);

/// Build custom content on demand.
type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

enum Content {
    Words(SharedString),
    Element(Draw),
}

/// A short explanation shown on hover or keyboard focus on a Treen pressable.
pub struct Tooltip {
    content: Content,
}

impl Tooltip {
    /// Show a text label in a high-contrast bubble.
    pub fn new(words: impl Into<SharedString>) -> Self {
        Self {
            content: Content::Words(words.into()),
        }
    }

    /// Add the effective shortcut to a text tooltip. Call inside the tooltip builder
    /// to reflect the latest bindings each time it opens.
    pub fn for_action(
        words: impl Into<SharedString>,
        action: &dyn Action,
        target: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> Self {
        let words = words.into();
        match crate::Kbd::shortcut_for(action, target, window, cx) {
            Some(keys) => Self::new(format!("{words} ({keys})")),
            None => Self::new(words),
        }
    }

    /// Render custom content on a themed surface.
    pub fn element<E: IntoElement>(builder: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self {
            content: Content::Element(Box::new(move |window, cx| builder(window, cx).into_any_element())),
        }
    }

    /// Build the view expected by GPUI's tooltip callback.
    pub fn build(self, _: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let margin = t.space().md;
        let fade = t.motion_tokens().duration_fade;
        let bubble = div()
            .id("tooltip")
            .role(Role::Tooltip)
            .font_family(t.font().family.clone());
        let bubble = match &self.content {
            Content::Words(words) => bubble
                .aria_label(words.clone())
                .max_w(MAX_WIDTH)
                .px(t.space().md)
                .py(t.space().xs + t.space().xxs)
                .rounded(t.radius().md)
                .bg(t.foreground)
                .text_color(t.background)
                .text_xs()
                .child(words.clone()),
            Content::Element(build) => bubble
                .px(t.space().sm)
                .py(t.space().xxs)
                .rounded(t.radius().md)
                .border_1()
                .border_color(t.border)
                .bg(t.popover)
                .text_color(t.popover_foreground)
                .text_sm()
                .shadow_md()
                .child(build(window, cx)),
        };
        // Keep the bubble clear of the pointer.
        div().child(
            div()
                .m(margin)
                .child(bubble)
                .with_animation("tooltip-in", Animation::new(fade), |d, t| d.opacity(t)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Tooltip;
    use gpui::{
        AppContext, Context, HeadlessAppContext, InputEvent as _, InteractiveElement as _, IntoElement, MouseMoveEvent,
        NoopTextSystem, ParentElement, Render, StatefulInteractiveElement as _, Styled, Window, div, point, px, size,
    };
    use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

    struct Host([Rc<Cell<usize>>; 2]);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .children(self.0.iter().cloned().enumerate().map(|(i, count)| {
                    div().id(("target", i)).size(px(40.)).tooltip(move |w, cx| {
                        let count = count.clone();
                        Tooltip::element(move |_, _| {
                            count.set(count.get() + 1);
                            div().size(px(16.))
                        })
                        .build(w, cx)
                    })
                }))
        }
    }

    #[test]
    fn tab_shows_one_hint_and_escape_dismisses_it_before_the_dialog() {
        use crate::tests::{press, themed_app};
        use gpui::FocusHandle;

        struct Dialog {
            scope: FocusHandle,
            builds: Rc<Cell<usize>>,
            renders: Rc<Cell<usize>>,
            dismissals: Rc<Cell<usize>>,
        }

        impl Render for Dialog {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let builds = self.builds.clone();
                let renders = self.renders.clone();
                let dismissals = self.dismissals.clone();
                treen_base::Modal {
                    focus: self.scope.clone(),
                    alert: false,
                    topmost: true,
                    dismiss_on_backdrop: true,
                }
                .host("dialog", div(), move |_, _| dismissals.set(dismissals.get() + 1))
                .child(crate::Clickable::new("first").size(px(40.)).tooltip(move |w, cx| {
                    builds.set(builds.get() + 1);
                    let renders = renders.clone();
                    Tooltip::element(move |_, _| {
                        renders.set(renders.get() + 1);
                        div().size(px(16.))
                    })
                    .build(w, cx)
                }))
                .child(crate::Button::new("other").label("Other"))
            }
        }

        let mut app = themed_app();
        let builds = Rc::new(Cell::new(0));
        let renders = Rc::new(Cell::new(0));
        let dismissals = Rc::new(Cell::new(0));
        let (host, cx) = app.add_window_view(|_, cx| Dialog {
            scope: cx.focus_handle(),
            builds: builds.clone(),
            renders: renders.clone(),
            dismissals: dismissals.clone(),
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            host.read(cx).scope.clone().focus(w, cx);
            w.draw(cx).clear(cx);
        });
        assert_eq!(builds.get(), 0);
        press(cx, "tab");
        assert_eq!(builds.get(), 1);
        assert!(renders.get() > 0);
        let focused = cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            w.focused(cx).unwrap()
        });
        assert_eq!(builds.get(), 1);
        press(cx, "escape");
        assert_eq!(dismissals.get(), 0);
        let hidden = renders.get();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            assert!(focused.is_focused(w));
        });
        assert_eq!(renders.get(), hidden);
        press(cx, "escape");
        assert_eq!(dismissals.get(), 1);
        press(cx, "tab");
        cx.update(|w, _| assert!(!focused.is_focused(w)));
        press(cx, "shift-tab");
        assert_eq!(builds.get(), 2);
        press(cx, "tab");
        let blurred = renders.get();
        press(cx, "escape");
        assert_eq!(renders.get(), blurred);
        assert_eq!(dismissals.get(), 2);
    }

    #[test]
    fn switching_targets_before_the_delay_only_shows_the_second_tooltip_until_exit() {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(|cx| {
            treen_theme::init(cx);
        });
        let first = Rc::new(Cell::new(0));
        let second = Rc::new(Cell::new(0));
        let window = app
            .open_window(size(px(400.), px(200.)), |_, cx| {
                cx.new(|_| Host([first.clone(), second.clone()]))
            })
            .unwrap();
        let hover = |app: &mut HeadlessAppContext, x| {
            app.update_window(window.into(), |_, w, cx| {
                w.draw(cx).clear(cx);
                let event = MouseMoveEvent {
                    position: point(px(x), px(10.)),
                    ..Default::default()
                };
                w.dispatch_event(event.to_platform_input(), cx);
                w.draw(cx).clear(cx);
            })
            .unwrap();
            app.run_until_parked();
        };
        hover(&mut app, 10.);
        assert_eq!(first.get(), 0);
        app.advance_clock(Duration::from_millis(100));
        hover(&mut app, 50.);
        assert_eq!(second.get(), 0);
        app.advance_clock(Duration::from_millis(600));
        app.run_until_parked();
        hover(&mut app, 50.);
        assert_eq!(first.get(), 0);
        assert!(second.get() > 0);
        hover(&mut app, 250.);
        let after_exit = second.get();
        hover(&mut app, 250.);
        assert_eq!(second.get(), after_exit);
    }
}
