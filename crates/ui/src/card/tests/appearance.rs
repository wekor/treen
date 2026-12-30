use super::*;

#[test]
fn repeated_cards_keep_their_text_and_caller_styles() {
    struct Reports;
    impl Render for Reports {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().children(["draft", "sent"].map(|id| {
                Card::new()
                    .id(id)
                    .w(px(180.))
                    .bg(cx.theme().success)
                    .title(String::from("Report"))
                    .description(id)
            }))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Reports);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(cx.theme().success))
        );
        let nodes = accessibility_nodes(w);
        assert!(!nodes.values().any(|n| n["aria"]["role"] == "Button"));
        for (text, count) in [("Report", 2), ("draft", 1), ("sent", 1)] {
            assert_eq!(
                nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "Label" && n["aria"]["value"] == text)
                    .count(),
                count,
                "{text}"
            );
        }
    });
}

#[test]
fn entering_cards_hide_the_outline_and_custom_shadows_until_the_fill_is_opaque() {
    use gpui::{AppContext as _, BoxShadow};

    let mut app = themed_app();
    let owner = app.update(|cx| cx.new(|_| ()));
    app.add_empty_window().update(|w, cx| {
        cx.set_reduce_motion(false);
        owner.update(cx, |_, cx| {
            let duration = cx.theme().motion_tokens().entrance.duration;
            let outline = crate::style::surface_ring(cx);
            let custom = BoxShadow::new(px(0.), px(4.), cx.theme().foreground.opacity(0.2)).blur_radius(px(3.));
            let mut sample = |card: Card, elapsed| {
                crate::begin_entrance(cx.background_executor().now() - elapsed, w, cx);
                let mut panel = card.layout(div(), false, w, cx);
                let style = panel.style();
                (style.opacity.unwrap_or(1.), style.box_shadow.take().unwrap_or_default())
            };
            let with_shadow = || Card::new().border_1().shadow(vec![custom.clone()]);
            for card in [Card::new(), with_shadow()] {
                let (opacity, shadows) = sample(card, duration / 4);
                assert!(opacity > 0. && opacity < 1.);
                assert!(shadows.is_empty());
            }
            assert_eq!(sample(Card::new(), duration), (1., vec![outline]));
            assert_eq!(sample(with_shadow(), duration), (1., vec![custom]));
            assert!(sample(Card::new().shadow_none(), duration).1.is_empty());
            assert!(sample(Card::new().border_1(), duration).1.is_empty());
        });
    });
}

#[test]
fn explicit_borders_use_the_theme_or_the_callers_color() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(200.))
                .child(Card::new().border_1().shadow(crate::soft_shadow(cx)).title("Report"))
                .child(Card::new().border_color(cx.theme().success).title("Ready"))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    cx.update(|w, cx| {
        let mut config = treen_theme::ThemeConfig::default();
        let color = config.colors.destructive;
        config.colors.border = color;
        config.resolve().unwrap().install(cx);
        w.draw(cx).clear(cx);
        let quads = w.painted_quads();
        for expected in [color, cx.theme().success] {
            assert!(
                quads
                    .iter()
                    .any(|q| { q.border_color == expected && q.border_widths.left.as_f32() == w.scale_factor() })
            );
        }
    });
}

#[test]
fn headings_and_body_follow_theme_changes_with_or_without_activation() {
    struct Reports;
    impl Render for Reports {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let line = |id: &'static str| div().debug_selector(move || id.into()).child("Report");
            let card = |title, body| {
                Card::new()
                    .id(title)
                    .title_slot(line(title))
                    .description_slot(line(body))
            };
            div()
                .w(px(240.))
                .child(card("title", "description"))
                .child(card("interactive-title", "interactive-description").on_click(|_, _, _| {}))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Reports);
    for (h4, expected) in [(1., 24.), (1.75, 28.)] {
        cx.update(|w, cx| {
            let mut config = treen_theme::ThemeConfig::from_json(
                r#"{"tokens":{"font":{"body_line_height":2},"typography":{"leading_snug":1.5}}}"#,
            )
            .unwrap();
            config.tokens.typography.h4.line_height = h4;
            config.resolve().unwrap().install(cx);
            w.refresh();
            w.draw(cx).clear(cx);
        });
        for id in ["title", "interactive-title"] {
            assert_eq!(cx.debug_bounds(id).unwrap().size.height, px(expected), "{id}");
        }
        for id in ["description", "interactive-description"] {
            assert_eq!(cx.debug_bounds(id).unwrap().size.height, px(28.), "{id}");
        }
    }
}
