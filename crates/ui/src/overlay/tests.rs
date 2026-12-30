use super::{active_dialog, close};
use crate::alert_dialog::{self, confirm};
use crate::tests::dispatch_key as press;
use crate::{Overlay, Saving, close_dialog, open_alert_dialog, open_dialog};
use gpui::{
    AnyWindowHandle, App, AppContext, ClickEvent, Context, HeadlessAppContext, InputEvent as _,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent, NoopTextSystem,
    ParentElement as _, Render, TestAppContext, Window, div, point, px, size,
};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("outside").tab_index(0)
    }
}

fn rendered_window() -> (HeadlessAppContext, AnyWindowHandle) {
    window_with_width(960.)
}

#[test]
fn modal_name_follows_the_last_title_unless_explicit() {
    struct Layers;
    impl Render for Layers {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().children(crate::modal_layers(window, cx))
        }
    }

    for (overlay, expected) in [
        (
            Overlay::dialog(|d, _, _| d.title("First").title("Final")),
            Some("Final"),
        ),
        (Overlay::sheet(|s, _, _| s.title("First").title("Final")), Some("Final")),
        (Overlay::dialog(|d, _, _| d.title("First").title(div())), None),
        (Overlay::sheet(|s, _, _| s.title("First").title(div())), None),
        (
            Overlay::dialog(|d, _, _| d.accessibility_label("Name").title("Title")),
            Some("Name"),
        ),
        (
            Overlay::sheet(|s, _, _| s.title("Title").accessibility_label("Name")),
            Some("Name"),
        ),
    ] {
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| Layers);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            overlay.open(w, cx);
            redraw(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            redraw(w, cx);
            let tree = crate::tests::accessibility_nodes(w);
            let dialog = tree
                .values()
                .map(|node| &node["aria"])
                .find(|aria| aria["role"] == "Dialog")
                .unwrap();
            assert_eq!(dialog["label"].as_str(), expected);
        });
    }
}

fn window_with_width(width: f32) -> (HeadlessAppContext, AnyWindowHandle) {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(size(px(width), px(640.)), crate::init(|_, _| Host))
        .unwrap();
    (app, window.into())
}

#[test]
fn dialog_widths_respect_the_viewport_and_explicit_overrides() {
    use crate::ActiveTheme as _;
    use gpui::{Styled as _, canvas, prelude::FluentBuilder as _};

    for (viewport, width, max_width, dialog, alert) in [
        (960., None, None, 384., 384.),
        (640., None, None, 384., 384.),
        (639., None, None, 607., 320.),
        (500., None, None, 468., 320.),
        (340., None, None, 308., 320.),
        (320., None, None, 288., 320.),
        (300., None, None, 268., 300.),
        (960., Some(520.), None, 520., 520.),
        (560., Some(448.), None, 448., 448.),
        (300., Some(512.), None, 268., 268.),
        (300., None, Some(240.), 240., 240.),
        (960., None, Some(520.), 384., 384.),
    ] {
        for (is_alert, expected) in [(false, dialog), (true, alert)] {
            let (mut app, handle) = window_with_width(viewport);
            app.update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(true);
                let measured = Rc::new(Cell::new(px(0.)));
                let content = {
                    let measured = measured.clone();
                    move || {
                        let measured = measured.clone();
                        canvas(move |bounds, _, _| measured.set(bounds.size.width), |_, (), _, _| {})
                            .w_full()
                            .h(px(10.))
                    }
                };
                if is_alert {
                    open_alert_dialog(w, cx, move |d, _, _| {
                        d.when_some(width, |d, w| d.w(px(w)))
                            .when_some(max_width, |d, max| d.max_w(px(max)))
                            .child(content())
                    });
                } else {
                    open_dialog(w, cx, move |d, _, _| {
                        d.when_some(width, |d, w| d.w(px(w)))
                            .when_some(max_width, |d, max| d.max_w(px(max)))
                            .child(content())
                    });
                }
                redraw(w, cx);
                let inset = cx.theme().space().s16;
                assert_eq!(
                    measured.get() + inset * 2.,
                    px(expected),
                    "viewport={viewport} width={width:?} max_width={max_width:?} alert={is_alert}"
                );
            })
            .unwrap();
        }
    }
}

#[test]
fn command_and_sheet_resolve_widths_against_the_whole_window() {
    use crate::{ActiveTheme as _, Command, CommandGroup, CommandItem, CommandState};
    use gpui::{Length, Styled as _, canvas, prelude::FluentBuilder as _, relative};

    for (viewport, rem, custom, dialog, sheet) in [
        (960., 16., None, 384., 384.),
        (640., 16., None, 384., 384.),
        (636., 16., None, 604., 477.),
        (500., 16., None, 468., 375.),
        (120., 16., None, 88., 90.),
        (560., 14., None, 336., 336.),
        (640., 18., None, 604., 480.),
        (720., 18., None, 432., 432.),
        (960., 16., Some(Length::from(px(520.))), 520., 520.),
        (960., 16., Some(Length::from(relative(0.5))), 480., 480.),
        (300., 16., Some(Length::from(px(520.))), 268., 268.),
    ] {
        let (mut app, handle) = window_with_width(viewport);
        app.update_window(handle, |_, w, cx| {
            let mut theme = treen_theme::ThemeConfig::default();
            theme.tokens.font.size = px(rem);
            theme.resolve().unwrap().install(cx);
            cx.set_reduce_motion(true);
            let left = Rc::new(Cell::new(px(0.)));
            let seen = left.clone();
            crate::open_sheet(w, cx, move |s, _, _| {
                let seen = seen.clone();
                s.when_some(custom, |s, width| s.w(width))
                    .child(canvas(move |bounds, _, _| seen.set(bounds.left()), |_, (), _, _| {}).h(px(10.)))
            });
            redraw(w, cx);
            let inset = cx.theme().space().s16 + crate::style::BORDER_WIDTH;
            assert_eq!(
                px(viewport) - left.get() + inset,
                px(sheet),
                "sheet viewport={viewport}"
            );
            crate::close_sheet(w, cx);

            let group = CommandGroup::untitled().item(CommandItem::new("Open"));
            let state = cx.new(|cx| CommandState::new(vec![group], w, cx));
            Command::new(&state)
                .when_some(custom, |c, width| c.w(width))
                .open(w, cx);
            redraw(w, cx);
            let rows = state.read(cx).scroll().bounds();
            assert_eq!(
                rows.size.width + cx.theme().space().s4 * 2.,
                px(dialog),
                "command viewport={viewport}"
            );
        })
        .unwrap();
    }
}

#[test]
fn dialogs_share_a_one_pixel_outer_ring_in_both_themes() {
    use crate::{ActiveTheme as _, AlertDialog, Dialog};
    use gpui::{BoxShadow, Styled as _};
    use treen_theme::{ThemeAppearance, ThemeConfig};

    let (mut app, handle) = rendered_window();
    app.update_window(handle, |_, w, cx| {
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            let ring = BoxShadow::new(px(0.), px(0.), cx.theme().foreground.opacity(0.1)).spread_radius(px(1.));
            for mut panel in [
                crate::dialog::draw(Dialog::new(), 1, w, cx),
                alert_dialog::draw(AlertDialog::new(), 2, w, cx),
            ] {
                assert_eq!(panel.style().box_shadow.as_deref(), Some(std::slice::from_ref(&ring)));
            }
        }
    })
    .unwrap();
}

#[test]
fn dialog_scroll_mask_keeps_the_entire_field_outline_visible() {
    use crate::{ActiveTheme as _, Input, InputState};

    for (invalid, focus_width) in [(false, 1.), (true, 1.), (false, 4.)] {
        let (mut app, handle) = rendered_window();
        app.update_window(handle, |_, w, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.metrics.focus_halo_width = px(focus_width);
            config.resolve().unwrap().install(cx);
            cx.set_reduce_motion(true);
            let field = cx.new(|cx| InputState::new(w, cx));
            open_dialog(w, cx, move |d, _, _| {
                d.title("Project").child(Input::new(&field).invalid(invalid))
            });
            redraw(w, cx);
        })
        .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let theme = cx.theme();
            let color = if invalid {
                theme.destructive.opacity(0.2)
            } else {
                theme.ring.opacity(0.5)
            };
            let quads = w.painted_quads();
            let outline = quads.iter().filter(|q| q.border_color == color);
            let bounds = outline.clone().next().expect("field outline").bounds;
            // GPUI can split a rounded outline across several masks.
            let visible = outline
                .map(|q| q.bounds.intersect(&q.content_mask.bounds))
                .reduce(|a, b| a.union(&b));
            assert_eq!(visible, Some(bounds), "invalid={invalid} focus_width={focus_width}");
        })
        .unwrap();
    }
}

#[test]
fn sheets_enter_from_their_own_edge_and_fit_the_window() {
    use crate::{ActiveTheme as _, SheetSide};
    use gpui::{Styled as _, canvas};

    for side in [SheetSide::Left, SheetSide::Right, SheetSide::Top, SheetSide::Bottom] {
        let (mut app, handle) = rendered_window();
        let marker = Rc::new(Cell::new(Default::default()));
        let seen = marker.clone();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(false);
            crate::open_sheet(w, cx, move |sheet, _, _| {
                let seen = seen.clone();
                sheet
                    .side(side)
                    .title("Panel")
                    .child(canvas(move |bounds, _, _| seen.set(bounds.origin), |_, (), _, _| {}).h(px(60.)))
            });
            redraw(w, cx);
        })
        .unwrap();
        let first = marker.get();
        app.advance_clock(Duration::from_millis(800));
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let panel = w
                .painted_quads()
                .iter()
                .find(|q| q.border_color == cx.theme().border)
                .expect("sheet with an edge border")
                .bounds
                .map(|v| px(v.as_f32() / w.scale_factor()));
            let room = w.viewport_size();
            let top = crate::title_bar::caption_height(w);
            let offset = first - marker.get();
            match side {
                SheetSide::Left | SheetSide::Right => {
                    let left = side == SheetSide::Left;
                    assert_eq!(panel.size, size(px(384.), room.height - top));
                    assert_eq!(panel.top(), top);
                    assert_eq!(panel.left(), if left { px(0.) } else { room.width - panel.size.width });
                    assert_eq!(
                        offset,
                        point(if left { -panel.size.width } else { panel.size.width }, px(0.))
                    );
                }
                SheetSide::Top | SheetSide::Bottom => {
                    assert_eq!(panel.size.width, room.width);
                    assert_eq!(panel.size.height, px(149.));
                    if side == SheetSide::Top {
                        assert_eq!(panel.top(), top);
                        assert_eq!(offset, point(px(0.), -panel.size.height));
                    } else {
                        assert_eq!(panel.bottom(), room.height);
                        assert_eq!(offset, point(px(0.), panel.size.height));
                    }
                }
            }
        })
        .unwrap();
    }
}

#[test]
fn a_sliding_sheet_is_opaque_and_clickable_at_its_painted_position() {
    use crate::ActiveTheme as _;
    use gpui::{Modifiers, Styled as _, relative};

    struct Layers;
    impl Render for Layers {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().children(crate::modal_layers(w, cx))
        }
    }

    let mut app = crate::tests::themed_app();
    let (_, cx) = app.add_window_view(|_, _| Layers);
    cx.simulate_resize(size(px(800.), px(480.)));
    cx.simulate_accessibility_activation();
    let clicks = Rc::new(Cell::new(0));
    let action = clicks.clone();
    let duration = cx.update(|w, cx| {
        cx.set_reduce_motion(false);
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let action = action.clone();
            sheet.w(relative(0.5)).title("Form").child(
                crate::Button::new("edit")
                    .label("Edit")
                    .w(px(88.))
                    .debug_selector(|| "edit".into())
                    .on_click(move |_, _, _| action.set(action.get() + 1)),
            )
        });
        redraw(w, cx);
        cx.theme().motion_tokens().duration_panel
    });
    cx.executor().advance_clock(duration / 2);
    cx.update(|w, cx| {
        redraw(w, cx);
        let quads = w.painted_quads();
        let panel = quads
            .iter()
            .find(|q| {
                q.background.as_solid() == Some(cx.theme().popover)
                    && q.bounds.size.width.as_f32() == 400. * w.scale_factor()
            })
            .expect("opaque half-width sheet");
        assert_eq!(panel.bounds.origin.x.as_f32() / w.scale_factor(), 600.);
        let nodes = crate::tests::accessibility_nodes(w);
        assert!(nodes.values().any(|node| node["aria"]["label"] == "Edit"));
    });
    let edit = cx.debug_bounds("edit").unwrap();
    assert!(edit.left() >= px(600.) && edit.right() <= px(800.), "{edit:?}");
    cx.simulate_click(edit.center(), Modifiers::default());
    assert_eq!(clicks.get(), 1, "{edit:?}");
}

fn notification_bounds(window: &mut Window, cx: &mut App) -> gpui::Bounds<gpui::Pixels> {
    use crate::ActiveTheme as _;

    redraw(window, cx);
    window
        .painted_quads()
        .iter()
        .filter(|q| q.background.as_solid() == Some(cx.theme().popover))
        .map(|q| q.bounds.map(|v| px(v.as_f32() / window.scale_factor())))
        .find(|b| b.size.width == cx.theme().metrics().notification_width)
        .expect("notification background")
}

#[test]
fn opening_replacing_or_closing_a_sheet_never_moves_a_visible_notification() {
    use crate::{Notification, SheetSide, push_notification};
    use gpui::{ParentElement as _, Styled as _, div, relative};

    let (mut app, handle) = window_with_width(800.);
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        push_notification(w, Notification::success("Saved"), cx);
        redraw(w, cx);
        let original = notification_bounds(w, cx);
        crate::open_sheet(w, cx, |sheet, _, _| sheet.w(relative(0.4)));
        assert_eq!(notification_bounds(w, cx), original);
        crate::open_sheet(w, cx, |sheet, _, _| {
            sheet.side(SheetSide::Bottom).child(div().h(px(140.)))
        });
        assert_eq!(notification_bounds(w, cx), original);
        crate::open_sheet(w, cx, |sheet, _, _| sheet.side(SheetSide::Left).w(px(240.)));
        assert_eq!(notification_bounds(w, cx), original);
        crate::close_sheet(w, cx);
        assert_eq!(notification_bounds(w, cx), original);
    })
    .unwrap();
}

#[test]
fn a_sheet_footer_never_displaces_the_notification() {
    use crate::{Notification, open_sheet, push_notification};
    use gpui::{Styled as _, prelude::FluentBuilder as _};

    let (mut app, handle) = rendered_window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        push_notification(w, Notification::info("Saved"), cx);
        redraw(w, cx);
        let original = notification_bounds(w, cx);
        let footer = Rc::new(Cell::new(true));
        let show = footer.clone();
        open_sheet(w, cx, move |s, _, _| {
            s.w_full().when(show.get(), |s| s.footer(div().h(px(64.))))
        });
        assert_eq!(notification_bounds(w, cx), original);
        footer.set(false);
        assert_eq!(notification_bounds(w, cx), original);
    })
    .unwrap();
}

#[test]
fn an_entering_sheet_does_not_move_the_notification() {
    use crate::{Notification, SheetSide, open_sheet, push_notification};
    use gpui::Styled as _;

    for side in [SheetSide::Bottom, SheetSide::Top] {
        let (mut app, handle) = rendered_window();
        let first = app
            .update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(true);
                push_notification(w, Notification::info("Saved"), cx);
                redraw(w, cx);
                let original = notification_bounds(w, cx);
                cx.set_reduce_motion(false);
                open_sheet(w, cx, move |s, _, _| s.side(side).h_full().footer(div().h(px(64.))));
                assert_eq!(notification_bounds(w, cx), original, "{side:?}");
                original
            })
            .unwrap();
        for elapsed in [83, 800] {
            app.advance_clock(Duration::from_millis(elapsed));
            app.update_window(handle, |_, w, cx| assert_eq!(notification_bounds(w, cx), first))
                .unwrap();
        }
    }
}

#[test]
fn restoring_motion_does_not_replay_sheet_entry() {
    use gpui::{Styled as _, canvas};
    let (mut app, handle) = rendered_window();
    let left = Rc::new(Cell::new(px(0.)));
    let seen = left.clone();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let seen = seen.clone();
            sheet
                .w(px(400.))
                .child(canvas(move |bounds, _, _| seen.set(bounds.left()), |_, (), _, _| {}).h(px(10.)))
        });
        redraw(w, cx);
    })
    .unwrap();
    let first = left.get();
    app.advance_clock(Duration::from_millis(20));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        redraw(w, cx);
        assert_eq!(left.get(), first);
    })
    .unwrap();
}

#[test]
fn small_alert_actions_share_a_row_in_both_narrow_and_wide_windows() {
    use crate::ActiveTheme as _;
    use gpui::Styled as _;
    for width in [300., 500., 960.] {
        let (mut app, handle) = window_with_width(width);
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            open_alert_dialog(w, cx, |d, _, cx| {
                d.small().title("Archive?").show_cancel(true).bg(cx.theme().success)
            });
            redraw(w, cx);
            let quads = w.painted_quads();
            let bounds = |color| {
                quads
                    .iter()
                    .find(|q| q.background.as_solid() == Some(color))
                    .expect("alert element")
                    .bounds
                    .map(|v| px(v.as_f32() / w.scale_factor()))
            };
            let panel = bounds(cx.theme().success);
            let action = bounds(cx.theme().primary);
            let panel_width = px(width.min(320.));
            let inset = cx.theme().space().s16;
            assert_eq!(panel.size.width, panel_width);
            assert_eq!(action.size, size((panel_width - px(40.)) * 0.5, px(32.)));
            assert_eq!(action.right(), panel.right() - inset);
            assert_eq!(action.bottom(), panel.bottom() - inset);
            assert_eq!(action.top() - panel.top(), inset * 2. + px(24.));
        })
        .unwrap();
    }
}

fn redraw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

fn assert_empty(window: &Window, cx: &App) {
    let overlays = super::ModalStack::get(window, cx).unwrap();
    assert!(overlays.sheet.is_none() && overlays.dialogs.is_empty());
}

#[test]
fn escape_closes_the_select_before_the_dialog_and_tab_stays_inside() {
    let (mut app, handle) = rendered_window();
    let last = app
        .update_window(handle, |_, window, cx| {
            let items = cx.new(|cx| crate::SelectState::new(vec!["A", "B"], Some(0), cx));
            let last = cx.focus_handle();
            let button = last.clone();
            open_dialog(window, cx, move |d, _, _| {
                d.close_button(false)
                    .child(crate::Select::new(&items))
                    .child(crate::Button::new("last").track_focus(&button).label("Last"))
            });
            redraw(window, cx);
            last
        })
        .unwrap();
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let trigger = window.focused(cx).unwrap();
        assert_ne!(trigger, last);
        press("down", window, cx);
        redraw(window, cx);
        assert!(!trigger.is_focused(window));
        press("escape", window, cx);
        redraw(window, cx);
        assert!(trigger.is_focused(window) && crate::has_dialog(window, cx));
        press("shift-tab", window, cx);
        assert!(last.is_focused(window));
        press("tab", window, cx);
        assert!(trigger.is_focused(window));
        press("space", window, cx);
        redraw(window, cx);
        press("tab", window, cx);
        redraw(window, cx);
        assert!(last.is_focused(window));
        press("escape", window, cx);
        assert!(!crate::has_dialog(window, cx));
    })
    .unwrap();
}

#[test]
fn form_tab_traversal_leaves_the_textarea_skips_disabled_fields_and_respects_composition() {
    use gpui::{EntityInputHandler as _, Focusable as _};
    let (mut app, handle) = rendered_window();
    let (notes, name) = app
        .update_window(handle, |_, w, cx| {
            let notes = cx.new(|cx| crate::TextareaState::new(w, cx));
            let skipped = cx.new(|cx| crate::InputState::new(w, cx));
            let name = cx.new(|cx| crate::InputState::new(w, cx));
            let fields = (notes.clone(), name.clone());
            open_dialog(w, cx, move |d, _, _| {
                d.close_button(false)
                    .child(crate::Textarea::new(&notes))
                    .child(crate::Input::new(&skipped).disabled(true))
                    .child(crate::Input::new(&name))
            });
            redraw(w, cx);
            fields
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(notes.focus_handle(cx).is_focused(w));
        press("tab", w, cx);
        redraw(w, cx);
        assert!(name.focus_handle(cx).is_focused(w));
        press("shift-tab", w, cx);
        redraw(w, cx);
        assert!(notes.focus_handle(cx).is_focused(w));
        notes.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "draft", None, w, cx));
        press("escape", w, cx);
        redraw(w, cx);
        assert!(!notes.read(cx).is_composing());
        assert!(notes.read(cx).value().is_empty());
        assert!(crate::has_dialog(w, cx));
        press("escape", w, cx);
        assert!(!crate::has_dialog(w, cx));
    })
    .unwrap();
}

#[test]
fn a_dialog_without_tab_stops_keeps_focus_off_the_page() {
    let (mut app, handle) = rendered_window();
    let scope = app
        .update_window(handle, |_, window, cx| {
            open_dialog(window, cx, |d, _, _| d.close_button(false).title("Details"));
            redraw(window, cx);
            window.focused(cx).unwrap()
        })
        .unwrap();
    app.update_window(handle, |_, window, cx| {
        for key in ["tab", "shift-tab"] {
            press(key, window, cx);
            assert!(scope.is_focused(window));
        }
    })
    .unwrap();
}

#[test]
fn a_destructive_alert_with_cancel_requires_moving_focus_to_confirm() {
    for confirm in [false, true] {
        let (mut app, handle) = rendered_window();
        let accepted = Rc::new(Cell::new(0));
        app.update_window(handle, |_, window, cx| {
            let count = accepted.clone();
            open_alert_dialog(window, cx, move |alert, _, _| {
                let count = count.clone();
                alert
                    .title("Delete draft?")
                    .show_cancel(true)
                    .ok_variant(crate::ButtonVariant::Destructive)
                    .on_ok(move |_, _, _| {
                        count.set(count.get() + 1);
                        true
                    })
            });
            redraw(window, cx);
        })
        .unwrap();
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            if confirm {
                press("tab", window, cx);
            }
            press("enter", window, cx);
            assert!(!crate::has_dialog(window, cx));
        })
        .unwrap();
        assert_eq!(accepted.get(), usize::from(confirm));
    }
}

#[test]
fn rejecting_confirmation_preserves_focus_and_allows_one_retry() {
    let (mut app, handle) = rendered_window();
    let attempts = Rc::new(Cell::new(0));
    app.update_window(handle, |_, w, cx| {
        let attempts = attempts.clone();
        open_alert_dialog(w, cx, move |alert, _, _| {
            let attempts = attempts.clone();
            alert.title("Save").on_ok(move |_, _, _| {
                attempts.set(attempts.get() + 1);
                attempts.get() == 2
            })
        });
        redraw(w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let focus = w.focused(cx).expect("confirmation button");
        let id = active_dialog(w, cx).expect("open confirmation");
        press("enter", w, cx);
        redraw(w, cx);
        assert_eq!(attempts.get(), 1);
        assert_eq!(active_dialog(w, cx), Some(id));
        assert!(focus.is_focused(w));
        press("enter", w, cx);
        assert_eq!(attempts.get(), 2);
        assert!(!crate::has_dialog(w, cx));
    })
    .unwrap();
}

#[test]
fn enter_only_accepts_an_alert_and_escape_and_backdrop_obey_dismissal() {
    let (mut app, handle) = rendered_window();
    let accepted = Rc::new(Cell::new(0));
    let closed = Rc::new(Cell::new(0));
    app.update_window(handle, |_, window, cx| {
        let done = closed.clone();
        Overlay::dialog(|d, _, _| d.close_button(false).title("Form"))
            .on_close(move |_, _| done.set(done.get() + 1))
            .open(window, cx);
        redraw(window, cx);
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        press("enter", window, cx);
        assert!(crate::has_dialog(window, cx));
        press("escape", window, cx);
    })
    .unwrap();
    assert_eq!(closed.get(), 1);
    app.update_window(handle, |_, window, cx| {
        assert!(!crate::has_dialog(window, cx));
        let clicks = accepted.clone();
        let done = closed.clone();
        Overlay::alert_dialog(move |alert, _, _| {
            let clicks = clicks.clone();
            alert.title("Confirm").on_ok(move |_, _, _| {
                clicks.set(clicks.get() + 1);
                true
            })
        })
        .on_close(move |_, _| done.set(done.get() + 1))
        .open(window, cx);
        redraw(window, cx);
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let position = point(px(20.), px(20.));
        let button = MouseButton::Left;
        window.dispatch_event(
            MouseDownEvent {
                button,
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button,
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        assert!(crate::has_dialog(window, cx));
        press("enter", window, cx);
        press("enter", window, cx);
    })
    .unwrap();
    assert_eq!(accepted.get(), 1);
    assert_eq!(closed.get(), 2);
}

#[test]
fn early_dialog_exit_only_takes_time_for_the_visible_distance() {
    let (mut app, handle) = rendered_window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        open_dialog(w, cx, |d, _, _| d.title("Details"));
        redraw(w, cx);
    })
    .unwrap();
    // A quarter of the default 100 ms entry shows 1 - 0.75^3 of the dialog.
    app.advance_clock(Duration::from_millis(25));
    app.update_window(handle, |_, w, cx| {
        close_dialog(w, cx);
        redraw(w, cx);
    })
    .unwrap();
    for (ms, remaining) in [(55, 1), (5, 0)] {
        app.advance_clock(Duration::from_millis(ms));
        app.update_window(handle, |_, w, cx| redraw(w, cx)).unwrap();
        app.update_window(handle, |_, w, cx| {
            assert_eq!(super::ModalStack::get(w, cx).unwrap().dialogs.len(), remaining);
        })
        .unwrap();
    }
}

#[test]
fn redrawing_and_finishing_the_exit_cannot_repeat_the_close_handler() {
    let (mut app, handle) = rendered_window();
    for overlay in [
        Overlay::sheet(|s, _, _| s.title("Sheet")),
        Overlay::dialog(|d, _, _| d.title("Dialog")),
        Overlay::alert_dialog(|a, _, _| a.title("Alert")),
    ] {
        let closed = Rc::new(Cell::new(0));
        let done = closed.clone();
        let id = app
            .update_window(handle, |_, window, cx| {
                let id = overlay.on_close(move |_, _| done.set(done.get() + 1)).open(window, cx);
                redraw(window, cx);
                redraw(window, cx);
                id
            })
            .unwrap();
        app.advance_clock(Duration::from_millis(250));
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            id.close(window, cx);
            redraw(window, cx);
        })
        .unwrap();
        assert_eq!(closed.get(), 1);
        app.advance_clock(Duration::from_millis(250));
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            id.close(window, cx);
        })
        .unwrap();
        app.update_window(handle, |_, window, cx| {
            assert_empty(window, cx);
        })
        .unwrap();
        assert_eq!(closed.get(), 1);
    }
}

#[test]
fn sheet_dismissal_can_be_vetoed_and_an_old_confirmation_cannot_close_its_replacement() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let asked = Rc::new(Cell::new(None));
    cx.update(|window, cx| {
        let request = asked.clone();
        Overlay::sheet(|s, _, _| s)
            .on_cancel(move |id, window, cx| {
                request.set(Some(id));
                open_alert_dialog(window, cx, |a, _, _| a);
            })
            .open(window, cx);
        crate::cancel_sheet(window, cx);
    });
    cx.update(|window, cx| {
        let old = asked.get().unwrap();
        assert_eq!(super::active_sheet(window, cx), Some(old.0));
        assert!(crate::has_dialog(window, cx));
        crate::open_sheet(window, cx, |s, _, _| s);
        let replacement = super::active_sheet(window, cx).unwrap();
        old.close(window, cx);
        close_dialog(window, cx);
        assert_eq!(super::active_sheet(window, cx), Some(replacement));
    });
}

#[test]
fn horizontal_swipes_move_the_nested_strip_without_scrolling_the_dialog_or_sheet() {
    use crate::tests::dispatch_swipe;
    use gpui::{ScrollHandle, StatefulInteractiveElement as _, Styled as _};

    for sheet in [false, true] {
        let (mut app, handle) = rendered_window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            let strip = ScrollHandle::new();
            let scroll = strip.clone();
            let content = move || {
                div().flex_none().h(px(1600.)).child(
                    div()
                        .id("strip")
                        .h(px(80.))
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&scroll)
                        .child(div().w(px(1400.)).h(px(80.))),
                )
            };
            if sheet {
                crate::open_sheet(w, cx, move |s, _, _| s.child(content()));
            } else {
                open_dialog(w, cx, move |d, _, _| d.child(content()));
            }
            redraw(w, cx);
            let bounds = strip.bounds();
            dispatch_swipe(bounds.center(), -48., 0., w, cx);
            redraw(w, cx);
            assert_eq!(strip.offset().x, px(-48.));
            assert_eq!(strip.bounds(), bounds, "sheet={sheet}");
            dispatch_swipe(bounds.center(), 0., -48., w, cx);
            redraw(w, cx);
            assert_eq!(strip.bounds().top(), bounds.top() - px(48.));
            assert_eq!(strip.offset().x, px(-48.));
        })
        .unwrap();
    }
}

#[test]
fn sheet_scrolls_only_its_body_and_stops_building_as_soon_as_it_closes() {
    use crate::SheetSide;
    for (side, x) in [
        (SheetSide::Right, 850.),
        (SheetSide::Left, 100.),
        (SheetSide::Top, 480.),
        (SheetSide::Bottom, 480.),
    ] {
        check_sheet_scroll(side, x);
    }
}

#[test]
fn sheet_padding_replaces_the_inset_of_every_section() {
    use gpui::{Bounds, Pixels, Styled as _, canvas};

    for (custom, left, right, top, bottom) in [
        (None, 16., 16., 16., 16.),
        (Some((0., 0.)), 0., 0., 0., 0.),
        (Some((24., 40.)), 24., 24., 40., 40.),
    ] {
        let (mut app, handle) = rendered_window();
        let seen = Rc::new(std::array::from_fn::<_, 3, _>(|_| {
            Cell::new(Bounds::<Pixels>::default())
        }));
        let marks = seen.clone();
        app.update_window(handle, |_, w, cx| {
            crate::open_sheet(w, cx, move |sheet, _, _| {
                let mark = |index: usize| {
                    let marks = marks.clone();
                    canvas(move |bounds, _, _| marks[index].set(bounds), |_, _, _, _| {})
                        .w_full()
                        .h(px(32.))
                };
                let sheet = sheet.title(mark(0)).child(mark(1)).footer(mark(2));
                match custom {
                    Some((x, y)) => sheet.px(px(x)).py(px(y)),
                    None => sheet,
                }
            });
            redraw(w, cx);
        })
        .unwrap();
        app.advance_clock(Duration::from_millis(800));
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let room = w.viewport_size();
            let edge = room.width - px(384.);
            let [title, body, footer] = seen.each_ref().map(Cell::get);
            assert_eq!(title.top(), crate::title_bar::caption_height(w) + px(top));
            // The heading always leaves room for the close button.
            assert_eq!(room.width - title.right(), px(f32::max(right, 32.)));
            for section in [body, footer] {
                assert_eq!(room.width - section.right(), px(right), "custom={custom:?}");
            }
            for section in [title, body, footer] {
                // The panel draws a one pixel border on its attached edge.
                assert_eq!(section.left() - edge, px(left + 1.), "custom={custom:?}");
            }
            assert_eq!(room.height - footer.bottom(), px(bottom));
        })
        .unwrap();
    }
}

#[test]
fn sheet_gap_and_close_button_follow_the_heading_inset() {
    use gpui::{DefiniteLength, Styled as _, prelude::FluentBuilder as _, relative, rems};

    struct Panel {
        padding: DefiniteLength,
        gap: f32,
        body: bool,
    }

    impl Render for Panel {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mark = |id: &'static str| div().debug_selector(move || id.into()).w_full().h(rems(1.5));
            let sheet = crate::Sheet::new()
                .side(crate::SheetSide::Top)
                .w(px(400.))
                .p(self.padding)
                .gap(px(self.gap))
                .title(mark("heading").h(rems(3.)))
                .when(self.body, |s| s.child(mark("body")))
                .footer(mark("footer"));
            let panel = crate::sheet::panel(sheet, 1, 1., w, cx).on_children_prepainted(|sections, w, _| {
                let heading = sections[0];
                let close = sections.last().unwrap();
                // The button stays on the first line of a two-line title.
                let line = rems(1.5).to_pixels(w.rem_size());
                assert_eq!(close.center().y, heading.bottom() - line * 1.5);
                assert!(close.left() >= heading.right() - px(32.));
            });
            div().size_full().flex().items_start().child(panel)
        }
    }

    for (padding, inset, gap, body) in [
        (px(0.).into(), 0., 0., true),
        (px(32.).into(), 32., 8., true),
        (relative(0.01), 4., 6., true),
        (relative(0.15), 60., 12., true),
        (px(16.).into(), 16., 6., false),
    ] {
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| Panel { padding, gap, body });
        cx.update(redraw);
        let title = cx.debug_bounds("heading").unwrap();
        let footer = cx.debug_bounds("footer").unwrap();
        assert_eq!(title.left(), footer.left());
        assert_eq!(footer.size.width, px(400. - 2. * inset));
        assert_eq!(title.size.width, px(400. - inset - f32::max(32., inset)));
        let previous = if body {
            let content = cx.debug_bounds("body").unwrap();
            assert_eq!(content.top() - title.bottom(), px(gap));
            assert_eq!(content.size.width, footer.size.width);
            content
        } else {
            title
        };
        assert_eq!(footer.top() - previous.bottom(), px(gap));
    }
}

#[test]
fn sheet_percentage_padding_is_preserved_at_the_end_of_a_scroll() {
    use crate::tests::dispatch_swipe;
    use gpui::{Styled as _, canvas, relative};

    let (mut app, handle) = rendered_window();
    let bottom = Rc::new(Cell::new(px(0.)));
    let seen = bottom.clone();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let seen = seen.clone();
            sheet
                .side(crate::SheetSide::Bottom)
                .h(px(320.))
                .py(relative(0.1))
                .child(canvas(move |bounds, _, _| seen.set(bounds.bottom()), |_, (), _, _| {}).h(px(1600.)))
        });
        redraw(w, cx);
        let room = w.viewport_size();
        assert!(bottom.get() > room.height);
        dispatch_swipe(point(room.width * 0.5, room.height - px(160.)), 0., -2000., w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let room = w.viewport_size();
        assert_eq!(room.height - bottom.get(), room.width * 0.1);
    })
    .unwrap();
}

#[test]
fn short_untitled_sheets_keep_the_close_button_inside_the_panel() {
    use gpui::Styled as _;

    struct ShortSheet(crate::SheetSide);

    impl Render for ShortSheet {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let sheet = crate::Sheet::new().side(self.0).p_0().child(div().h(px(24.)));
            let panel = crate::sheet::panel(sheet, 1, 1., w, cx).on_children_prepainted(|sections, _, _| {
                let body = sections[0];
                let close = sections.last().unwrap();
                assert!(close.bottom() <= body.bottom(), "close={close:?}, body={body:?}");
            });
            div().size_full().flex().items_start().child(panel)
        }
    }

    for side in [crate::SheetSide::Bottom, crate::SheetSide::Top] {
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| ShortSheet(side));
        cx.update(redraw);
    }
}

#[test]
fn sheet_focus_starts_in_the_body_before_the_close_button() {
    use gpui::Styled as _;

    let (mut app, handle) = rendered_window();
    let action = app
        .update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            let action = cx.focus_handle();
            let focus = action.clone();
            crate::open_sheet(w, cx, move |s, _, _| {
                s.p(px(32.))
                    .title("Details")
                    .child(crate::Button::new("edit").track_focus(&focus).label("Edit"))
            });
            redraw(w, cx);
            action
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        assert!(action.is_focused(w));
        press("tab", w, cx);
        redraw(w, cx);
        press("enter", w, cx);
        assert_empty(w, cx);
    })
    .unwrap();
}

fn check_sheet_scroll(side: crate::SheetSide, x: f32) {
    use gpui::{PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, Styled, TouchPhase, canvas};

    let (mut app, handle) = rendered_window();
    let positions = Rc::new(std::array::from_fn::<_, 3, _>(|_| Cell::new(px(0.))));
    let observed = positions.clone();
    let form = Rc::downgrade(&positions);
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let marker = |index: usize| {
                let observed = observed.clone();
                canvas(move |bounds, _, _| observed[index].set(bounds.top()), |_, _, _, _| {}).h(px(32.))
            };
            sheet
                .side(side)
                .title(marker(0))
                .child(marker(1))
                .child(div().h(px(2000.)))
                .footer(marker(2))
        });
        redraw(w, cx);
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(250));
    let before = app
        .update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let before = positions.each_ref().map(Cell::get);
            w.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(x), px(200.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(-405.))),
                    modifiers: Default::default(),
                    touch_phase: TouchPhase::Moved,
                    source: ScrollSource::Pointer,
                }),
                cx,
            );
            before
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let [heading, body, footer] = positions.each_ref().map(Cell::get);
        assert_eq!((heading, footer), (before[0], before[2]));
        assert!(body < before[1]);
        crate::close_sheet(w, cx);
        assert_empty(w, cx);
        redraw(w, cx);
    })
    .unwrap();
    drop(positions);
    assert!(form.upgrade().is_none(), "a closed sheet still holds its form");
}

#[test]
fn an_old_completion_is_scoped_to_its_window_and_does_not_survive_a_screen_change() {
    let mut app = TestAppContext::single();
    let mut first = app.add_empty_window().clone();
    let second = app.add_empty_window();
    let id = first.update(|window, cx| open_dialog(window, cx, |d, _, _| d));
    second.update(|window, cx| {
        let other = open_dialog(window, cx, |d, _, _| d);
        id.close(window, cx);
        assert_eq!(active_dialog(window, cx), Some(other.0));
    });
    first.update(|window, cx| {
        crate::clear_overlays(window, cx);
        let next = open_dialog(window, cx, |d, _, _| d);
        id.close(window, cx);
        assert_eq!(active_dialog(window, cx), Some(next.0));
    });
}

#[test]
fn closing_a_covered_form_keeps_the_alert_focused_and_skips_the_form_on_return() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        let saving = Saving::default();
        open_dialog(window, cx, |d, _, _| d);
        let form = active_dialog(window, cx).unwrap();
        assert!(saving.start(window, cx));
        open_alert_dialog(window, cx, |a, _, _| a);
        let alert = active_dialog(window, cx).unwrap();
        let focus = window.focused(cx).unwrap();
        saving.end(true, window, cx);
        super::forget(form, window, cx);
        assert!(focus.is_focused(window));
        close_dialog(window, cx);
        super::forget(alert, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_palette_reopened_during_exit_has_one_editor_and_keeps_the_original_return_target() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    cx.update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        let commands = cx.new(|cx| crate::CommandState::new(Vec::new(), window, cx));
        let first = crate::open_command(&commands, window, cx);
        first.close(window, cx);
        let next = crate::open_command(&commands, window, cx);
        assert_ne!(first, next);
        assert_eq!(super::ModalStack::get(window, cx).unwrap().dialogs.len(), 1);
        assert!(!first.close_for_action(window, cx));
        assert!(next.close_for_action(window, cx));
        assert!(page.is_focused(window));
    });
}

#[test]
fn reopening_a_covered_palette_cannot_steal_focus_or_dispatch_through_another_dialog() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let commands = cx.new(|cx| crate::CommandState::new(Vec::new(), window, cx));
        let palette = crate::open_command(&commands, window, cx);
        let alert = open_alert_dialog(window, cx, |d, _, _| d);
        let focus = window.focused(cx).unwrap();
        assert_eq!(crate::open_command(&commands, window, cx), palette);
        assert!(!palette.close_for_action(window, cx));
        assert!(focus.is_focused(window));
        assert_eq!(active_dialog(window, cx), Some(alert.0));
    });
}

#[test]
fn a_replacement_dialog_returns_focus_to_the_page_after_both_exits() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let first = active_dialog(window, cx).unwrap();
        close_dialog(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let second = active_dialog(window, cx).unwrap();
        super::forget(first, window, cx);
        close_dialog(window, cx);
        super::forget(second, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_sheet_opened_under_a_dialog_waits_its_turn_for_focus() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let dialog = active_dialog(window, cx).unwrap();
        let focus = window.focused(cx).unwrap();
        crate::open_sheet(window, cx, |s, _, _| s);
        let sheet = super::active_sheet(window, cx).unwrap();
        assert!(focus.is_focused(window));
        close_dialog(window, cx);
        super::forget(dialog, window, cx);
        assert!(
            super::ModalStack::get(window, cx)
                .unwrap()
                .sheet
                .as_ref()
                .unwrap()
                .scope
                .handle
                .is_focused(window)
        );
        crate::close_sheet(window, cx);
        super::forget(sheet, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_closing_alert_cannot_confirm_again() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        open_alert_dialog(window, cx, |d, _, _| d);
        let id = active_dialog(window, cx).unwrap();
        let ok: alert_dialog::OnOk = Rc::new(|_, _, _| true);
        let event = ClickEvent::default();
        assert!(confirm(id, &ok, &event, window, cx));
        close(id, window, cx);
        assert!(!confirm(id, &ok, &event, window, cx));
    });
}

#[test]
fn a_hidden_or_invalid_confirmation_does_not_dismiss_another_layer() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        open_alert_dialog(window, cx, |d, _, _| d);
        let id = active_dialog(window, cx).unwrap();
        let invalid: alert_dialog::OnOk = Rc::new(|_, _, _| false);
        let event = ClickEvent::default();
        assert!(!confirm(id, &invalid, &event, window, cx));
        assert_eq!(active_dialog(window, cx), Some(id));
        open_dialog(window, cx, |d, _, _| d);
        let hidden: alert_dialog::OnOk = Rc::new(|_, _, _| panic!("hidden alert was activated"));
        assert!(!confirm(id, &hidden, &event, window, cx));
    });
}

#[test]
fn a_sheet_closed_by_its_owner_notifies_it_once_after_the_update() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let owner = cx.update(|window, cx| {
        let owner = cx.new(|_| 0);
        let weak = owner.downgrade();
        Overlay::sheet(|sheet, _, _| sheet)
            .on_close(move |_, cx| {
                weak.update(cx, |closed, _| *closed += 1).unwrap();
            })
            .open(window, cx);
        owner.update(cx, |_, cx| {
            crate::close_sheet(window, cx);
            crate::close_sheet(window, cx);
        });
        owner
    });
    cx.update(|_, cx| assert_eq!(*owner.read(cx), 1));
}

#[test]
fn replacing_a_sheet_finalizes_the_old_form_without_clearing_the_new_one() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let original = Saving::default();
    let next = Saving::default();
    let closed = Rc::new(Cell::new(0));
    let owner = cx.update(|window, cx| {
        let owner = cx.new(|_| Some(original.clone()));
        let weak = owner.downgrade();
        let calls = closed.clone();
        Overlay::sheet(|s, _, _| s)
            .on_close(move |_, cx| {
                calls.set(calls.get() + 1);
                weak.update(cx, |draft, _| {
                    draft.take_if(|d| d.same_form(&original));
                })
                .unwrap();
            })
            .open(window, cx);
        owner.update(cx, |draft, cx| {
            *draft = Some(next.clone());
            crate::open_sheet(window, cx, |s, _, _| s);
        });
        owner
    });
    assert_eq!(closed.get(), 1);
    cx.update(|_, cx| assert!(owner.read(cx).as_ref().unwrap().same_form(&next)));
}

#[test]
fn an_exiting_dialog_stops_receiving_input_and_respects_explicit_focus_changes() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        let other = cx.focus_handle();
        page.focus(window, cx);
        let dialog = open_dialog(window, cx, |d, _, _| d);
        dialog.close(window, cx);
        assert!(window.focused(cx).is_none());
        other.focus(window, cx);
        super::forget(dialog.0, window, cx);
        assert!(other.is_focused(window));
    });
}

#[test]
fn a_closed_sheet_does_not_take_focus_from_the_next_dialog() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        crate::open_sheet(window, cx, |sheet, _, _| sheet);
        let id = super::ModalStack::get(window, cx).unwrap().sheet.as_ref().unwrap().id;
        crate::close_sheet(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let focus = window.focused(cx).unwrap();
        super::forget(id, window, cx);
        assert!(focus.is_focused(window));
        assert!(super::ModalStack::get(window, cx).unwrap().sheet.is_none());
    });
}

#[test]
fn a_late_sheet_response_cannot_dismiss_or_set_errors_on_the_next_form() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let saving = Saving::default();
        for saved in [true, false] {
            crate::open_sheet(window, cx, |sheet, _, _| sheet);
            assert!(saving.start_sheet(window, cx));
            assert!(!saving.start_sheet(window, cx));
            crate::close_sheet(window, cx);
            crate::open_sheet(window, cx, |sheet, _, _| sheet);
            let next = super::active_sheet(window, cx).unwrap();
            assert!(!saving.end(saved, window, cx));
            assert_eq!(super::active_sheet(window, cx), Some(next));
            assert!(saving.start_sheet(window, cx));
            assert!(saving.end(saved, window, cx));
            assert_eq!(super::active_sheet(window, cx), (!saved).then_some(next));
        }
    });
}

#[test]
fn a_late_save_leaves_the_new_dialog_open() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let saving = Saving::default();
        open_dialog(window, cx, |d, _, _| d);
        assert!(saving.start(window, cx));
        assert!(!saving.start(window, cx));
        close_dialog(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let second = active_dialog(window, cx).unwrap();
        saving.end(true, window, cx);
        assert_eq!(active_dialog(window, cx), Some(second));
        assert!(saving.start(window, cx));
        saving.end(false, window, cx);
        assert!(!saving.busy());
        assert_eq!(active_dialog(window, cx), Some(second));
        assert!(saving.start(window, cx));
        saving.end(true, window, cx);
        assert!(active_dialog(window, cx).is_none());
    });
}

/// The content builder must be unnecessary even for forms opened and closed during an owner update.
fn unrendered_overlays() -> [Overlay; 3] {
    [
        Overlay::sheet(|_, _, _| panic!("rendered a closed sheet")),
        Overlay::dialog(|_, _, _| panic!("rendered a closed dialog")),
        Overlay::alert_dialog(|_, _, _| panic!("rendered a closed confirmation")),
    ]
}

#[test]
fn closing_before_first_draw_notifies_once_and_releases_focus() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for overlay in unrendered_overlays() {
        let count = Rc::new(Cell::new(0));
        let calls = count.clone();
        let page = cx.update(|window, cx| {
            let page = cx.focus_handle();
            page.focus(window, cx);
            let id = overlay
                .on_close(move |_, _| calls.set(calls.get() + 1))
                .open(window, cx);
            id.close(window, cx);
            id.close(window, cx);
            assert_eq!(count.get(), 0);
            page
        });
        assert_eq!(count.get(), 1);
        cx.update(|window, cx| {
            assert!(page.is_focused(window));
            assert_empty(window, cx);
        });
    }
}

#[test]
fn a_sheet_replaced_before_first_draw_notifies_once() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let next = cx.update(|window, cx| {
        let old = Overlay::sheet(|_, _, _| panic!("rendered a replaced sheet"))
            .on_close(move |_, _| calls.set(calls.get() + 1))
            .open(window, cx);
        let next = crate::open_sheet(window, cx, |s, _, _| s);
        old.close(window, cx);
        next
    });
    assert_eq!(count.get(), 1);
    cx.update(|window, cx| assert_eq!(super::active_sheet(window, cx), Some(next.0)));
}

#[test]
fn cancellation_checks_live_state_and_only_a_committed_close_notifies() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for overlay in unrendered_overlays() {
        let dirty = Rc::new(Cell::new(false));
        let checked = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let (unsaved, asked, done) = (dirty.clone(), checked.clone(), closed.clone());
        cx.update(|window, cx| {
            let id = overlay
                .on_cancel(move |id, window, cx| {
                    asked.set(true);
                    if !unsaved.get() {
                        id.close(window, cx);
                    }
                })
                .on_close(move |_, _| done.set(true))
                .open(window, cx);
            dirty.set(true);
            id.dismiss(window, cx);
        });
        assert!(checked.get());
        assert!(!closed.get());
        dirty.set(false);
        cx.update(|window, cx| {
            if crate::has_dialog(window, cx) {
                crate::cancel_dialog(window, cx);
            } else {
                crate::cancel_sheet(window, cx);
            }
        });
        assert!(closed.get());
    }
}

#[test]
fn clearing_notifications_repaints_without_a_host_update() {
    let (mut app, window) = rendered_window();
    let quads = |app: &mut HeadlessAppContext| {
        app.run_until_parked();
        app.update_window(window, |_, w, _| w.painted_quads().len()).unwrap()
    };
    let empty = quads(&mut app);
    app.update_window(window, |_, w, cx| {
        cx.set_reduce_motion(true);
        crate::push_notification(w, crate::Notification::info("Saved"), cx);
    })
    .unwrap();
    assert!(quads(&mut app) > empty);
    app.update_window(window, |_, w, cx| crate::clear_overlays(w, cx))
        .unwrap();
    assert_eq!(quads(&mut app), empty);
}

#[test]
fn shutdown_releases_notifications_and_manually_mounted_dialogs() {
    let (mut app, first) = rendered_window();
    let second = app
        .open_window(size(px(640.), px(480.)), |_, cx| cx.new(|_| Host))
        .unwrap();
    let handles = [first, second.into()].map(|window| {
        app.update_window(window, |_, w, cx| {
            let form = cx.new(|_| "Edit");
            let weak = form.downgrade();
            Overlay::dialog(move |d, _, cx| d.title(*form.read(cx)))
                .on_close(|_, _| panic!("discarding a window should not run the close action"))
                .open(w, cx);
            crate::push_notification(w, crate::Notification::info("Saved"), cx);
            let list = super::WindowLayers::get(w, cx).unwrap().toasts.first().unwrap();
            (weak, list.downgrade())
        })
        .unwrap()
    });
    app.run_until_parked();
    app.update(App::shutdown);
    for (form, notifications) in handles {
        assert!(form.upgrade().is_none());
        assert!(notifications.upgrade().is_none());
    }
}

#[test]
fn clearing_the_screen_discards_queued_and_active_callbacks() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let next = cx.update(|window, cx| {
        let sheet = Overlay::sheet(|s, _, _| s)
            .on_close(|_, _| panic!("old sheet notified the new screen"))
            .open(window, cx);
        sheet.close(window, cx);
        let dialog = Overlay::dialog(|d, _, _| d)
            .on_cancel(|_, _, _| panic!("old dialog intercepted dismissal on the new screen"))
            .on_close(|_, _| panic!("screen reset fired the old close handler"))
            .open(window, cx);
        dialog.dismiss(window, cx);
        crate::clear_overlays(window, cx);
        open_dialog(window, cx, |d, _, _| d)
    });
    cx.update(|window, cx| assert_eq!(active_dialog(window, cx), Some(next.0)));
}
