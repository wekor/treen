use super::field;
use crate::tests::{press, themed_app};
use gpui::{
    Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, Styled, Window, div, point, px,
};

#[test]
fn default_text_fields_share_a_radius_and_keep_their_own_heights() {
    use crate::{Input, InputState, Textarea, TextareaState};
    use gpui::{AppContext as _, Entity};

    struct Editors(Entity<InputState>, Entity<TextareaState>);

    impl Render for Editors {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(320.))
                .flex()
                .flex_col()
                .child(Input::new(&self.0))
                .child(Textarea::new(&self.1))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|w, cx| {
        Editors(
            cx.new(|cx| InputState::new(w, cx)),
            cx.new(|cx| TextareaState::new(w, cx)),
        )
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scale = w.scale_factor();
        let mut observed = [false; 2];
        for q in w.painted_quads() {
            let bounds = q.bounds.map(|n| px(n.as_f32() / scale));
            if bounds.size.width == px(320.) && q.corner_radii.top_left.as_f32() > 0. {
                let editor = usize::from(bounds.top() > px(0.));
                assert_eq!(bounds.size.height, [px(32.), px(64.)][editor]);
                let r = q.corner_radii.map(|n| n.as_f32() / scale);
                assert_eq!([r.top_left, r.top_right, r.bottom_left, r.bottom_right], [10.; 4]);
                observed[editor] = true;
            }
        }
        assert_eq!(observed, [true; 2]);
    });
}

#[test]
fn plain_field_labels_focus_their_own_enabled_editor_after_redraw() {
    use crate::{Input, InputState};
    use gpui::{AppContext as _, Entity, Focusable as _};
    struct Pair([Entity<InputState>; 2], bool);
    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.))
                .flex()
                .flex_col()
                .children(["First", "Second"].into_iter().enumerate().map(|(i, name)| {
                    div().h(px(100.)).child(
                        field()
                            .label(name)
                            .child(Input::new(&self.0[i]).disabled(i == 1 && self.1)),
                    )
                }))
        }
    }
    let mut app = themed_app();
    let (view, cx) =
        app.add_window_view(|w, cx| Pair(std::array::from_fn(|_| cx.new(|cx| InputState::new(w, cx))), false));
    for (index, disabled) in [(0, false), (1, false), (1, true)] {
        cx.update(|w, cx| {
            w.blur(cx);
            view.update(cx, |pair, cx| {
                pair.1 = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(point(px(8.), px(index as f32 * 100. + 5.)), Modifiers::default());
        cx.update(|w, cx| {
            for (i, state) in view.read(cx).0.iter().enumerate() {
                assert_eq!(state.read(cx).focus_handle(cx).is_focused(w), i == index && !disabled);
            }
        });
    }
}

#[test]
fn label_focuses_the_radio_group_tab_stop_without_changing_selection() {
    use crate::{Radio, RadioGroup};
    use gpui::ElementId;

    struct Host(Vec<ElementId>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            field().label("Mode").child(
                RadioGroup::new("choices")
                    .selected_id("second")
                    .child(Radio::new("first").label("First"))
                    .child(Radio::new("second").label("Second"))
                    .child(Radio::new("third").label("Third"))
                    .on_change(cx.listener(|s, id: &ElementId, _, _| s.0.push(id.clone()))),
            )
        }
    }
    let mut app = themed_app();
    let (host, cx) = app.add_window_view(|_, _| Host(Vec::new()));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_click(point(px(8.), px(8.)), Modifiers::default());
    cx.update(|_, cx| assert!(host.read(cx).0.is_empty()));
    press(cx, "down");
    cx.update(|_, cx| assert_eq!(host.read(cx).0, [ElementId::from("third")]));
}

#[test]
fn the_label_skips_disabled_sliders_and_targets_the_first_range_thumb() {
    use crate::Slider;

    struct Host(Vec<[f64; 2]>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            field()
                .label("Range")
                .child(Slider::new("disabled").disabled(true))
                .child(
                    Slider::between("range", [20., 80.])
                        .on_change(cx.listener(|s, value: &[f64; 2], _, _| s.0.push(*value))),
                )
        }
    }
    let mut app = themed_app();
    let (host, cx) = app.add_window_view(|_, _| Host(Vec::new()));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_click(point(px(8.), px(8.)), Modifiers::default());
    cx.update(|_, cx| assert!(host.read(cx).0.is_empty()));
    press(cx, "right");
    cx.update(|_, cx| assert_eq!(host.read(cx).0, [[21., 80.]]));
}

#[test]
fn field_labels_use_the_compact_line_height() {
    struct Name;
    impl Render for Name {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            field()
                .text_base()
                .label_fn(|_, _| div().debug_selector(|| "label".into()).child("Name"))
        }
    }
    let mut app = themed_app();
    app.update(|cx| {
        let mut config = treen_theme::ThemeConfig::default();
        config.tokens.typography.leading_snug = 1.5;
        config.resolve().unwrap().install(cx);
    });
    let (_, cx) = app.add_window_view(|_, _| Name);
    let rem = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.rem_size()
    });
    assert_eq!(cx.debug_bounds("label").unwrap().size.height, rem * 1.5);
}
