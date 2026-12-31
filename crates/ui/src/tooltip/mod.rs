//! Text and custom hints share pointer timing in a Treen window. GPUI
//! hosts keyboard hints and triggers outside a Treen root.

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
    shortcut: Option<SharedString>,
    description: Option<SharedString>,
}

impl Tooltip {
    /// Show a text label in a high-contrast bubble.
    pub fn new(words: impl Into<SharedString>) -> Self {
        Self {
            shortcut: None,
            description: None,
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
        Self {
            shortcut: crate::Kbd::shortcut_for(action, target, window, cx),
            ..Self::new(words)
        }
    }

    /// Add a second line of supporting text below the main content.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Render custom content on a themed surface.
    pub fn element<E: IntoElement>(builder: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self {
            shortcut: None,
            description: None,
            content: Content::Element(Box::new(move |window, cx| builder(window, cx).into_any_element())),
        }
    }

    /// Build the view expected by GPUI's tooltip callback.
    pub fn build(self, _: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

pub(crate) fn attach(
    mut control: crate::Pressable,
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> crate::Pressable {
    let keyboard_focus = window.last_input_was_keyboard() && control.focus_handle(window, cx).is_focused(window);
    let hints = crate::surface::registration(window, cx)
        .filter(|_| !keyboard_focus)
        .map(|entry| &entry.hints);
    attach_hint(control, text, hints)
}

pub(crate) fn attach_hint(
    control: crate::Pressable,
    text: SharedString,
    hints: Option<&treen_base::TooltipGroup>,
) -> crate::Pressable {
    if let Some(hints) = hints {
        return control.pointer_hint(hints, text, Anchor::TopCenter);
    }
    control.tooltip_with_key(text.clone(), move |window, cx| {
        Tooltip::new(text.clone()).build(window, cx)
    })
}

// The panel's ID survives switches. Animate a single surface, measuring the
// natural width only when the label or the available space changes.
pub(crate) fn draw(
    text: SharedString,
    mut target: Bounds<Pixels>,
    placement: Anchor,
    grace: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    // Keep the previous bubble across small gaps, but hide it over unrelated content.
    if grace && !target.dilate(cx.theme().space().s12).contains(&window.mouse_position()) {
        return Empty.into_any_element();
    }
    let tip = Tooltip::new(text.clone());
    if cx.reduce_motion() || !crate::TooltipDefaults::global(cx).move_transition {
        return anchored()
            .anchor(placement.opposite())
            .attach(target, placement)
            .child(tip.surface(window, cx, None))
            .into_any_element();
    }
    let motion = cx.theme().motion_tokens();
    let slide = treen_base::Transition::new(motion.duration_control).with_easing(motion.easing_move);
    target.origin.x = slide.sample("x", target.center().x, window, cx) - target.size.width / 2.;
    target.origin.y = slide.sample("y", target.center().y, window, cx) - target.size.height / 2.;
    let natural = window.with_global_id(text.into(), |id, w| {
        let theme = cx.theme();
        let font_size = crate::Size::Small.control_text_size(theme).to_pixels(w.rem_size());
        let metrics = (font_size, w.viewport_size().width, theme.font().family.clone());
        w.with_element_state(id, |last: Option<((Pixels, Pixels, SharedString), Pixels)>, w| {
            let width = match last {
                Some((previous, width)) if metrics == previous => width,
                _ => {
                    tip.surface(w, cx, None)
                        .into_any_element()
                        .layout_as_root(size(AvailableSpace::MaxContent, AvailableSpace::MaxContent), w, cx)
                        .width
                }
            };
            (width, (metrics, width))
        })
    });
    let width = slide.sample("width", natural, window, cx);
    anchored()
        .anchor(placement.opposite())
        .attach(target, placement)
        .child(tip.surface(window, cx, Some((width, natural))).w(width))
        .into_any_element()
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.surface(window, cx, None)
    }
}

impl Tooltip {
    fn surface(&self, window: &mut Window, cx: &mut App, widths: Option<(Pixels, Pixels)>) -> Div {
        let t = cx.theme();
        let margin = t.space().s12;
        let fade = t.motion_tokens().duration_fade;
        let bubble = div()
            .id("tooltip")
            .role(Role::Tooltip)
            .font_family(t.font().family.clone());
        let bubble = match &self.content {
            Content::Words(words) => {
                let (label, header) = if let Some(keys) = &self.shortcut {
                    let header = crate::h_flex()
                        .gap_3()
                        .justify_between()
                        .child(div().min_w_0().child(words.clone()))
                        .child(crate::Kbd::hint(keys).text_color(t.background.opacity(0.8)));
                    (format!("{words} ({keys})").into(), header.into_any_element())
                } else {
                    (words.clone(), words.clone().into_any_element())
                };
                let label = if let Some(detail) = &self.description {
                    format!("{label}\n{detail}").into()
                } else {
                    label
                };
                // Use the small control type scale so a hint can reuse the
                // glyphs already on screen. Detail text stays at body weight.
                let bubble = bubble
                    .aria_label(label)
                    .max_w(MAX_WIDTH.min((window.viewport_size().width - margin * 2.).max(px(1.))))
                    .px(t.space().s12)
                    .py(t.space().s6)
                    .rounded(t.radius().r8)
                    .bg(t.foreground)
                    .text_color(t.background)
                    .text_size(crate::Size::Small.control_text_size(t))
                    .font_weight(FontWeight::MEDIUM);
                // Size the background to the animated width. Lay text out
                // at its destination width so it never reflows mid-slide.
                if let Some((width, natural)) = widths
                    && width != natural
                {
                    let padding = t.space().s12 * 2.;
                    bubble
                        .w((width - margin * 2.).max(px(0.)))
                        .overflow_hidden()
                        .child(div().w((natural - padding - margin * 2.).max(px(0.))).child(header))
                } else {
                    bubble.child(header)
                }
            }
            Content::Element(build) => bubble
                .px(t.space().s8)
                .py(t.space().s2)
                .rounded(t.radius().r8)
                .border_1()
                .border_color(t.border)
                .bg(t.popover)
                .text_color(t.popover_foreground)
                .text_sm()
                .shadow_md()
                .child(build(window, cx)),
        };
        let bubble = if let Some(detail) = &self.description {
            bubble.child(
                div()
                    .mt_1()
                    .opacity(0.8)
                    .font_weight(FontWeight::NORMAL)
                    .text_xs()
                    .child(detail.clone()),
            )
        } else {
            bubble
        };
        // Keep the bubble clear of the pointer.
        div().child(div().m(margin).child(bubble.with_animation(
            "tooltip-in",
            Animation::new(fade),
            crate::animation::fade,
        )))
    }
}

#[cfg(test)]
mod shared_tests;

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
                    crate::Pressable::new(("target", i))
                        .size(px(40.))
                        .tooltip(move |w, cx| {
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
                .child(crate::Pressable::new("first").size(px(40.)).tooltip(move |w, cx| {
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
    fn pointer_hint_follows_occlusion_without_a_mouse_move() {
        use crate::{ActiveTheme as _, Button, clamped, tests::themed_app, truncated};
        use gpui::{Background, Entity, Modifiers, StyleRefinement, VisualTestContext};

        struct Targets;
        impl Render for Targets {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let text = "A long filename that extends beyond the edge of this label";
                div()
                    .flex()
                    .flex_col()
                    .w(px(160.))
                    .child(
                        Button::new("save")
                            .label("Save")
                            .tooltip("Save changes")
                            .w_full()
                            .h(px(40.)),
                    )
                    .child(truncated("single", text).h(px(40.)))
                    .child(clamped("multiple", text).h(px(40.)))
                    .child(
                        Button::new("disabled")
                            .disabled(true)
                            .label("Send")
                            .tooltip("Select a recipient")
                            .w_full()
                            .h(px(40.)),
                    )
            }
        }

        struct Page {
            targets: Entity<Targets>,
            cached: bool,
            covered: bool,
        }

        impl Render for Page {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let page = div().relative().size_full();
                let page = if self.cached {
                    page.child(self.targets.clone().cached(StyleRefinement::default().size_full()))
                } else {
                    page.child(self.targets.clone())
                };
                if self.covered {
                    page.child(div().absolute().inset_0().occlude())
                } else {
                    page
                }
            }
        }

        for cached in [false, true] {
            let mut app = themed_app();
            let (page, cx) = app.add_window_view(|_, cx| {
                cx.set_reduce_motion(true);
                Page {
                    targets: cx.new(|_| Targets),
                    cached,
                    covered: false,
                }
            });
            let visible = |cx: &mut VisualTestContext| {
                cx.run_until_parked();
                cx.update(|w, cx| {
                    let bubble: Background = cx.theme().foreground.into();
                    w.painted_quads().iter().any(|q| q.background == bubble)
                })
            };
            let cover = |covered, cx: &mut VisualTestContext| {
                page.update(cx, |page, cx| {
                    page.covered = covered;
                    cx.notify();
                });
            };
            cx.update(|w, cx| w.draw(cx).clear(cx));
            for y in [20., 60., 100., 140.] {
                cx.simulate_mouse_move(point(px(75.), px(y)), None, Modifiers::default());
                assert!(!visible(cx));
                cx.executor().advance_clock(Duration::from_millis(700));
                assert!(visible(cx), "cached={cached} y={y}");
                cover(true, cx);
                assert!(!visible(cx));
                cover(false, cx);
                assert!(visible(cx));
                cx.simulate_mouse_move(point(px(320.), px(160.)), None, Modifiers::default());
                assert!(!visible(cx));
            }
            // Cover the trigger before GPUI's delay expires, then exit while hidden.
            cx.simulate_mouse_move(point(px(75.), px(20.)), None, Modifiers::default());
            cx.run_until_parked();
            cover(true, cx);
            assert!(!visible(cx));
            cx.executor().advance_clock(Duration::from_millis(700));
            assert!(!visible(cx));
            cx.simulate_mouse_move(point(px(320.), px(160.)), None, Modifiers::default());
            cover(false, cx);
            assert!(!visible(cx));
        }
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
