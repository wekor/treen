use super::{Accordion, AccordionItem};
use crate::{
    Button,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, px};

struct Sections {
    keys: Vec<&'static str>,
    open: Vec<SharedString>,
    multiple: bool,
    changes: usize,
}

impl Sections {
    fn new(multiple: bool) -> Self {
        Self {
            keys: vec!["First", "Locked", "Last"],
            open: vec!["First".into()],
            multiple,
            changes: 0,
        }
    }
}

impl Render for Sections {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Accordion::new("options")
            .heading_level(2)
            .w(px(300.))
            .multiple(self.multiple)
            .items(self.keys.iter().map(|&key| {
                AccordionItem::new(key, key)
                    .open(self.open.contains(&key.into()))
                    .disabled(key == "Locked")
                    .child(Button::new("inside").label("Apply"))
            }))
            .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
                this.changes += 1;
                this.open = keys.to_vec();
                cx.notify();
            }))
    }
}

#[test]
fn single_and_multiple_only_change_on_activation_and_follow_stable_keys() {
    for multiple in [false, true] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Sections::new(multiple));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
        });
        let first = cx.update(|w, cx| w.focused(cx).unwrap());
        press(cx, "down");
        let last = cx.update(|w, cx| w.focused(cx).unwrap());
        assert_ne!(first, last);
        for (key, target) in [("down", &first), ("up", &last), ("home", &first), ("end", &last)] {
            press(cx, key);
            cx.update(|w, cx| {
                assert!(target.is_focused(w));
                assert_eq!(view.read(cx).changes, 0);
            });
        }
        view.update(cx, |this, cx| {
            this.keys.reverse();
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        press(cx, "enter");
        cx.update(|w, cx| {
            let group = view.read(cx);
            assert_eq!(group.changes, 1);
            assert_eq!(group.open.contains(&"First".into()), multiple);
            assert_eq!(group.open[0], "Last");
            if multiple {
                assert_eq!(group.open[1], "First");
            }
            let nodes = accessibility_nodes(w);
            let roles = |role| nodes.values().filter(|n| n["aria"]["role"] == role).count();
            assert_eq!(roles("Heading"), 3);
            assert!(
                nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "Heading")
                    .all(|n| n["aria"]["level"] == 2)
            );
            assert_eq!(roles("Region"), if multiple { 2 } else { 1 });
        });
        press(cx, "space");
        cx.update(|_, cx| {
            let group = view.read(cx);
            assert_eq!(group.changes, 2);
            assert_eq!(group.open.len(), usize::from(multiple));
            assert!(!group.open.contains(&"Last".into()));
        });
    }
}

#[test]
fn duplicate_open_flags_in_single_mode_and_keys_from_panel_content() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Sections {
        open: vec!["Last".into(), "First".into()],
        ..Sections::new(false)
    });
    cx.simulate_accessibility_activation();
    let inner = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let expanded = |label| {
            nodes
                .values()
                .any(|n| n["aria"]["label"] == label && n["aria"]["expanded"] == true)
        };
        assert!(expanded("First"));
        assert!(!expanded("Last"));
        w.focus_next(cx);
        w.focus_next(cx);
        w.focused(cx).unwrap()
    });
    press(cx, "end");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert!(inner.is_focused(w));
        assert_eq!(view.read(cx).changes, 0);
    });
}

#[test]
fn required_sections_allow_switching_but_keep_the_last_enabled_panel_open() {
    use crate::IconName;
    struct Required {
        multiple: bool,
        disabled: bool,
        open: Vec<SharedString>,
        changes: usize,
    }
    impl Render for Required {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Accordion::new("settings")
                .bordered(true)
                .disabled(self.disabled)
                .multiple(self.multiple)
                .collapsible(false)
                .item(AccordionItem::new("locked", "Locked").disabled(true))
                .items(["First", "Next"].map(|key| {
                    AccordionItem::new(key, key)
                        .title(key)
                        .icon(IconName::Settings)
                        .open(self.open.contains(&key.into()))
                        .child("Details")
                }))
                .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
                    this.changes += 1;
                    this.open = keys.to_vec();
                    cx.notify();
                }))
        }
    }
    for multiple in [false, true] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Required {
            multiple,
            disabled: false,
            open: Vec::new(),
            changes: 0,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(
                accessibility_nodes(w)
                    .values()
                    .any(|n| n["aria"]["label"] == "First" && n["aria"]["expanded"] == true)
            );
            w.focus_next(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 0));
        press(cx, "down");
        press(cx, "space");
        cx.update(|_, cx| {
            let state = view.read(cx);
            assert_eq!(state.changes, 1);
            assert_eq!(state.open.len(), if multiple { 2 } else { 1 });
            assert_eq!(state.open.last().unwrap().as_ref(), "Next");
        });
        view.update(cx, |s, cx| {
            s.disabled = true;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        press(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).changes, 1));
    }
}

#[test]
fn activating_accessibility_mid_press_preserves_focus_and_the_pending_click() {
    use gpui::{Modifiers, MouseButton, point};

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Sections::new(false));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let at = point(px(260.), px(16.));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    let focused = cx.update(|w, cx| w.focused(cx).unwrap());
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(focused.is_focused(w));
        let nodes = accessibility_nodes(w);
        assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Heading").count(), 3);
        let header = nodes
            .values()
            .map(|n| &n["aria"])
            .find(|n| n["label"] == "First" && n["role"] == "Button")
            .unwrap();
        assert!(header["on_action"].as_array().unwrap().iter().any(|x| x == "Collapse"));
    });
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).changes, 1);
        assert!(view.read(cx).open.is_empty());
    });
}

#[test]
fn a_custom_title_keeps_keyed_state_across_accessibility_and_style_changes() {
    use gpui::{App, RenderOnce, prelude::FluentBuilder as _};
    use std::{cell::Cell, rc::Rc};

    #[derive(IntoElement)]
    struct Title(Rc<Cell<usize>>);
    impl RenderOnce for Title {
        fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
            w.use_keyed_state("title", cx, |_, _| self.0.set(self.0.get() + 1));
            "Title"
        }
    }
    struct Group(Rc<Cell<usize>>, bool);
    impl Render for Group {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let item = AccordionItem::new("key", "Details").title(Title(self.0.clone()));
            Accordion::new("group").item(item.when(self.1, |item| item.p_1()))
        }
    }
    let mut app = themed_app();
    let count = Rc::<Cell<usize>>::default();
    let (group, cx) = app.add_window_view(|_, _| Group(count.clone(), false));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for styled in [true, false] {
        group.update(cx, |group, cx| {
            group.1 = styled;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    assert_eq!(count.get(), 1);
}

#[test]
fn reordering_during_collapse_preserves_the_height_of_each_panel() {
    use crate::ActiveTheme as _;
    use gpui::{Pixels, div};
    use std::{cell::Cell, rc::Rc};

    struct Group {
        tall_open: bool,
        reversed: bool,
        height: Rc<Cell<Pixels>>,
    }
    impl Render for Group {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut items = [
                AccordionItem::new("small", "Small").open(true).child(div().h(px(32.))),
                AccordionItem::new("tall", "Tall")
                    .open(self.tall_open)
                    .child(div().h(px(104.))),
            ];
            if self.reversed {
                items.reverse();
            }
            let height = self.height.clone();
            div()
                .on_children_prepainted(move |bounds, _, _| height.set(bounds[0].size.height))
                .child(Accordion::new("group").multiple(true).items(items))
        }
    }

    let mut app = themed_app();
    let height = Rc::<Cell<Pixels>>::default();
    let (view, cx) = app.add_window_view(|_, _| Group {
        tall_open: true,
        reversed: false,
        height: height.clone(),
    });
    let clock = cx.executor();
    let half = cx.update(|_, cx| {
        cx.set_reduce_motion(false);
        cx.theme().motion_tokens().duration_panel / 2
    });
    let mut draw = |open, reversed| {
        cx.update(|w, cx| {
            view.update(cx, |group, _| {
                group.tall_open = open;
                group.reversed = reversed;
            });
            w.refresh();
            w.draw(cx).clear(cx);
            height.get()
        })
    };
    let full = draw(true, false);
    assert_eq!(draw(false, false), full);
    clock.advance_clock(half);
    let mid = draw(false, false);
    assert_eq!(draw(false, true), mid);
    clock.advance_clock(half);
    let small = draw(false, true);
    assert!(small < mid && mid < full);
    assert!(full - small >= px(104.));
}

#[test]
fn group_size_is_inherited_unless_the_item_overrides_it() {
    use crate::{Sizable as _, Size};
    use gpui::{InteractiveElement as _, div};

    struct Sizes;
    impl Render for Sizes {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let item =
                |key: &'static str| AccordionItem::new(key, key).title(div().debug_selector(|| key.into()).h(px(8.)));
            Accordion::new("sizes")
                .items([
                    item("inherited"),
                    item("small").small(),
                    item("tiny").xsmall(),
                    item("pixels").with_size(px(48.)),
                ])
                .large()
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Sizes);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    use crate::ActiveTheme as _;
    let theme = cx.update(|_, cx| cx.theme().clone());
    let mut top = px(0.);
    for (name, size) in [
        ("inherited", Size::Large),
        ("small", Size::Small),
        ("tiny", Size::XSmall),
        ("pixels", px(48.).into()),
    ] {
        let bounds = cx.debug_bounds(name).unwrap();
        assert_eq!(bounds.left(), px(1.));
        let height = match size {
            // Large headers have 12 px padding and a transparent border around the 16 px icon.
            Size::Large => px(42.),
            _ => size.control_height(&theme),
        };
        assert_eq!(bounds.center().y, top + height / 2.);
        top += height + px(1.);
    }
}

#[test]
fn bordered_sections_inset_the_trigger_and_content_together() {
    use crate::{ActiveTheme as _, style::BORDER_WIDTH};
    use gpui::{InteractiveElement as _, div};

    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let marker = |id: &'static str| div().debug_selector(|| id.into()).w_full().h(px(8.));
            Accordion::new("settings").w(px(240.)).bordered(true).item(
                AccordionItem::new("sync", "Sync")
                    .open(true)
                    .title(marker("title"))
                    .child(marker("body")),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Sample);
    let inset = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        BORDER_WIDTH + cx.theme().space().s16
    });
    let body = cx.debug_bounds("body").unwrap();
    assert_eq!(cx.debug_bounds("title").unwrap().left(), inset + BORDER_WIDTH);
    assert_eq!(body.left(), inset);
    assert_eq!(body.right(), px(240.) - inset);
}

#[test]
fn hovering_a_header_underlines_its_title_without_filling_the_row() {
    use crate::ActiveTheme as _;
    use gpui::{Modifiers, point};

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Sections::new(false));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    let header = point(px(240.), px(16.));
    let outside = point(px(320.), px(16.));
    for open in [false, true] {
        cx.simulate_click(header, Modifiers::default());
        for position in [header, outside] {
            cx.simulate_mouse_move(position, None, Modifiers::default());
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(!view.read(cx).open.is_empty(), open);
                assert!(
                    !w.painted_quads()
                        .iter()
                        .any(|q| q.background.as_solid() == Some(cx.theme().muted))
                );
                assert_eq!(!w.painted_underlines().is_empty(), position == header);
            });
        }
    }
}

#[test]
fn item_title_hover_and_panel_styles_have_separate_bounds() {
    use crate::ActiveTheme as _;
    use gpui::{Modifiers, div, point};

    struct StyledItem(bool);
    impl Render for StyledItem {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = cx.theme();
            Accordion::new("styled").w(px(240.)).item(
                AccordionItem::new("one", "First")
                    .open(true)
                    .disabled(self.0)
                    .bg(t.muted)
                    .px(px(10.))
                    .title_style(|s| s.bg(t.primary).min_h(px(44.)))
                    .hover(|s| s.bg(t.success))
                    .content_style(|s| s.bg(t.destructive).p(px(12.)))
                    .child(div().h(px(30.))),
            )
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| StyledItem(false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let quads = w.painted_quads();
        let bounds = |color| {
            quads
                .iter()
                .find(|q| q.background.as_solid() == Some(color))
                .unwrap()
                .bounds
                .map(|v| px(v.as_f32() / w.scale_factor()))
        };
        let section = bounds(cx.theme().muted);
        let title = bounds(cx.theme().primary);
        let body = bounds(cx.theme().destructive);
        assert_eq!(section.size.width, px(240.));
        assert_eq!(title.size.width, px(220.));
        assert_eq!(title.size.height, px(44.));
        assert_eq!(body.size.height, px(54.));
        assert_eq!(title.bottom(), body.top());
        assert_eq!(body.bottom(), section.bottom());
    });
    for (y, disabled, hovered) in [(60., false, false), (20., false, true), (20., true, false)] {
        view.update(cx, |v, cx| {
            v.0 = disabled;
            cx.notify();
        });
        cx.simulate_mouse_move(point(px(80.), px(y)), None, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(w.painted_underlines().is_empty());
            assert_eq!(
                w.painted_quads()
                    .iter()
                    .any(|q| q.background.as_solid()
                        == Some(cx.theme().success.opacity(if disabled { 0.5 } else { 1. }))),
                hovered
            );
        });
    }
}

#[test]
fn direction_mirrors_headers_without_moving_focus_or_changing_traversal() {
    use crate::{Collapsible, LayoutDirection};
    use gpui::{App, InteractiveElement as _, RenderOnce, div};

    #[derive(IntoElement)]
    struct CheckAlignment;
    impl RenderOnce for CheckAlignment {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            assert_eq!(window.text_style().text_align, LayoutDirection::global(cx).text_align());
            "Details"
        }
    }

    struct Directions;
    impl Render for Directions {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let label = |name: &'static str| div().debug_selector(|| name.into()).w_full().h(px(10.));
            div()
                .w(px(260.))
                .child(
                    Accordion::new("auto")
                        .item(AccordionItem::new("a", "First").title(label("auto")))
                        .item(AccordionItem::new("b", "Next")),
                )
                .child(
                    Accordion::new("ltr")
                        .direction(LayoutDirection::Ltr)
                        .item(AccordionItem::new("a", "First").title(label("ltr"))),
                )
                .child(
                    Accordion::new("rtl")
                        .direction(LayoutDirection::Rtl)
                        .item(AccordionItem::new("a", "First").title(label("rtl"))),
                )
                .child(Collapsible::new("separate", "More").open(true).child(CheckAlignment))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Directions);
    let first = cx.update(|w, cx| {
        assert_eq!(LayoutDirection::global(cx), LayoutDirection::Ltr);
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.focused(cx).unwrap()
    });
    let center = |cx: &mut gpui::VisualTestContext, id| cx.debug_bounds(id).unwrap().center().x;
    let left = center(cx, "ltr");
    let right = center(cx, "rtl");
    assert!(left < right);
    assert_eq!(center(cx, "auto"), left);
    cx.update(|_, cx| LayoutDirection::Rtl.set_global(cx));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(first.is_focused(w));
    });
    assert_eq!(center(cx, "auto"), right);
    assert_eq!(center(cx, "ltr"), left);
    press(cx, "down");
    cx.update(|w, _| assert!(!first.is_focused(w)));
    press(cx, "up");
    cx.update(|w, _| assert!(first.is_focused(w)));
    cx.update(|_, cx| LayoutDirection::Ltr.set_global(cx));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(center(cx, "auto"), left);
    assert_eq!(center(cx, "rtl"), right);
}
