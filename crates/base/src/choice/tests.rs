use crate::{
    Pressable,
    test_support::{accessibility_nodes, press, supports_action},
};
use crate::{RadioOption, radio_group};
use gpui::Axis;
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, Modifiers, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::rc::Rc;

struct Choices {
    order: [&'static str; 3],
    checked: Option<&'static str>,
    picks: Vec<&'static str>,
    parent: usize,
    next: FocusHandle,
    disabled: bool,
}

impl Render for Choices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.order.map(|name| RadioOption {
            id: name.into(),
            checked: self.checked == Some(name),
            disabled: self.disabled || name == "Blocked",
            on_select: Some(Rc::new(cx.listener(move |this, selected: &bool, _, cx| {
                assert!(*selected);
                this.picks.push(name);
                this.checked = Some(name);
                cx.notify();
            }))),
        });
        let (group, controls) = radio_group("choices".into(), Axis::Horizontal, &items, |item| item, window, cx);
        let controls = controls
            .zip(self.order)
            .map(|(radio, name)| radio.size(px(40.)).accessibility_label(name));
        div()
            .id("row")
            .on_click(cx.listener(|this, _, _, _| this.parent += 1))
            .child(group.aria_label("Mode").flex().children(controls))
            .child(Pressable::new("next").size(px(40.)).track_focus(&self.next))
    }
}

fn choices<'a>(
    app: &'a mut TestAppContext,
    checked: Option<&'static str>,
) -> (gpui::Entity<Choices>, &'a mut VisualTestContext) {
    let (view, cx) = app.add_window_view(|_, cx| Choices {
        order: ["First", "Blocked", "Last"],
        checked,
        picks: Vec::new(),
        parent: 0,
        next: cx.focus_handle(),
        disabled: false,
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    (view, cx)
}

#[test]
fn group_starts_at_the_checked_radio_and_has_one_tab_stop() {
    let mut app = TestAppContext::single();
    let (view, cx) = choices(&mut app, Some("Last"));
    cx.update(|w, cx| {
        w.focus_next(cx);
        let radio = w.focused(cx).unwrap();
        assert!(!view.read(cx).next.is_focused(w));
        w.focus_next(cx);
        assert!(view.read(cx).next.is_focused(w));
        w.focus_prev(cx);
        assert!(radio.is_focused(w));
    });
    for key in ["space", "enter", "shift-left", "end"] {
        press(cx, key);
    }
    cx.update(|_, cx| assert!(view.read(cx).picks.is_empty()));
    for key in ["right", "down", "up", "left", "home", "end"] {
        press(cx, key);
    }
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).picks, ["First", "Last", "First", "Last", "First", "Last"]);
        assert_eq!(view.read(cx).parent, 0);
    });
}

#[test]
fn fallback_focus_uses_enabled_ids_across_reordering_and_disabling() {
    let mut app = TestAppContext::single();
    let (view, cx) = choices(&mut app, Some("Blocked"));
    cx.update(|w, cx| {
        w.focus_next(cx);
        let focus = w.focused(cx).unwrap();
        view.update(cx, |choices, cx| {
            choices.order.reverse();
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
    });
    press(cx, "space");
    press(cx, "home");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).picks, ["First", "Last"]);
        view.update(cx, |choices, cx| {
            choices.disabled = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        assert!(view.read(cx).next.is_focused(w));
        w.focus_next(cx);
        assert!(view.read(cx).next.is_focused(w));
    });
}

#[test]
fn clicks_select_only_new_enabled_options_and_never_activate_the_row() {
    let mut app = TestAppContext::single();
    let (view, cx) = choices(&mut app, None);
    for x in [20., 20., 60., 100., 100.] {
        cx.simulate_click(point(px(x), px(20.)), Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).picks, ["First", "Last"]);
        assert_eq!(view.read(cx).parent, 0);
    });
}

#[test]
fn accessible_choices_report_selection_and_block_disabled_activation() {
    let mut app = TestAppContext::single();
    let (_, cx) = choices(&mut app, Some("Last"));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let find = |name: &str| nodes.values().map(|n| &n["aria"]).find(|n| n["label"] == name).unwrap();
        assert_eq!(find("Mode")["role"], "RadioGroup");
        for name in ["First", "Blocked", "Last"] {
            let radio = find(name);
            assert_eq!(radio["role"], "RadioButton");
            assert_eq!(radio["selected"], name == "Last");
            assert_eq!(supports_action(radio, "Click"), name != "Blocked");
        }
    });
}
