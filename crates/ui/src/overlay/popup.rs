//! Anchor popup panels to their triggers during GPUI prepaint.

use crate::ActiveTheme as _;
use crate::style::ringed_shadow;
use gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, AvailableSpace, Bounds, Div, ElementId, IntoElement, Pixels,
    Point, Stateful, Styled, Window, ease_out_quint,
};
use std::time::Duration;

/// Keep the one-pixel ring outside the panel's layout and scroll bounds.
pub(crate) fn surface(panel: Stateful<Div>, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    ringed_shadow(panel, cx)
        .relative()
        .rounded(theme.radius().r10)
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
}

/// Animate the surface that owns the shadows, including its outer ring.
pub(crate) fn enter(panel: Stateful<Div>, id: impl Into<ElementId>, travel: Pixels, cx: &App) -> AnyElement {
    let motion = cx.theme().motion_tokens();
    panel
        .with_animation(
            id,
            Animation::new(motion.duration_popup).with_easing(motion.easing_out),
            crate::animation::fade_slide(travel),
        )
        .into_any_element()
}

/// Both picker panels enter from above the field. Each keeps its own theme duration.
pub(crate) fn show_picker(
    bounds: Bounds<Pixels>,
    panel: Stateful<Div>,
    id: impl Into<ElementId>,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) {
    let space = cx.theme().space();
    let panel = panel.with_animation(
        id,
        Animation::new(duration).with_easing(ease_out_quint()),
        crate::animation::fade_slide(-space.s8),
    );
    show(bounds, Anchor::TopLeft, space.s4, panel, window, cx);
}

pub(crate) fn show(
    trigger: Bounds<Pixels>,
    anchor: Anchor,
    gap: Pixels,
    panel: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) {
    // Base wraps the anchored panel in GPUI's deferred element. Prepainting that
    // wrapper schedules both passes of the panel outside the trigger's clip.
    let mut popup = treen_base::anchored_popover(trigger, anchor, gap, cx.theme().space().s8, panel).into_any_element();
    let space = window.viewport_size().map(AvailableSpace::Definite);
    popup.prepaint_as_root(Point::default(), space, window, cx);
}

/// Prepaint inside the root menu's overlay. The caller paints all panels in order.
pub(crate) fn prepaint_submenu(
    row: Bounds<Pixels>,
    panel: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let space = cx.theme().space();
    let direction = treen_base::LayoutDirection::global(cx);
    let mut popup =
        treen_base::anchored_submenu(row, direction, space.s4 * 2., space.s4, space.s8, panel).into_any_element();
    let room = window.viewport_size().map(AvailableSpace::Definite);
    popup.prepaint_as_root(Point::default(), room, window, cx);
    popup
}

#[cfg(test)]
mod tests {
    use crate::{
        ActiveTheme as _, Button, DatePicker, Popover, Select, SelectItem, SelectState,
        menu::{DropdownMenu, PopupMenuItem},
        tests::themed_app,
    };
    use gpui::StatefulInteractiveElement as _;
    use gpui::{
        AppContext, Context, Entity, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
        ScrollHandle, Styled as _, Window, div, point, px,
    };

    enum Control {
        Dropdown,
        WideDropdown,
        Select(Entity<SelectState>),
        Popover,
        Date,
    }

    struct Host {
        control: Control,
        left: f32,
        width: f32,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let field = match &self.control {
                Control::Dropdown | Control::WideDropdown => Button::new("trigger")
                    .label("Menu")
                    .w(px(if matches!(self.control, Control::WideDropdown) {
                        self.width
                    } else {
                        100.
                    }))
                    .dropdown_menu(|menu, _, _| menu.item(PopupMenuItem::new("Action")))
                    .into_any_element(),
                Control::Select(state) => Select::new(state).into_any_element(),
                Control::Popover => Popover::new("options")
                    .trigger(Button::new("trigger").label("Menu").w(px(100.)))
                    .content(|_, _, _| div().size(px(60.)))
                    .into_any_element(),
                Control::Date => {
                    DatePicker::new("date", chrono::NaiveDate::from_ymd_opt(2024, 2, 27).unwrap()).into_any_element()
                }
            };
            div().pl(px(self.left)).child(div().w(px(self.width)).child(field))
        }
    }

    fn check_placement(build: impl FnOnce(&mut Context<Host>) -> Control) {
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = app.add_window_view(|_, cx| Host {
            control: build(cx),
            left: 20.,
            width: 192.,
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_click(point(px(50.), px(16.)), Modifiers::default());
        for (left, width) in [(20., 192.), (180., 240.), (30., 184.)] {
            cx.update(|w, cx| {
                view.update(cx, |host, cx| {
                    host.left = left;
                    host.width = width;
                    cx.notify();
                });
                // Inspect the first draw, before a stale anchor can correct itself.
                w.draw(cx).clear(cx);
                let panel = w
                    .painted_quads()
                    .iter()
                    .find(|q| {
                        q.background.as_solid() == Some(cx.theme().popover)
                            && q.bounds.origin.y.as_f32() > 32. * w.scale_factor()
                    })
                    .expect("open panel")
                    .bounds;
                let x = panel.origin.x.as_f32() / w.scale_factor();
                let (expected_x, expected_width) = match view.read(cx).control {
                    Control::Dropdown => (left, 128.),
                    Control::WideDropdown | Control::Select(_) => (left, width),
                    Control::Popover => ((left + 50. - 144.).max(8.), 288.),
                    Control::Date => (left, 212.),
                };
                assert_eq!(x, expected_x);
                assert_eq!(panel.size.width.as_f32() / w.scale_factor(), expected_width);
            });
        }
    }

    #[test]
    fn dropdown_follows_its_button_in_the_same_frame() {
        check_placement(|_| Control::Dropdown);
        check_placement(|_| Control::WideDropdown);
    }

    #[test]
    fn popover_follows_its_button_in_the_same_frame() {
        check_placement(|_| Control::Popover);
    }

    #[test]
    fn date_picker_follows_its_field_in_the_same_frame() {
        check_placement(|_| Control::Date);
    }

    #[test]
    fn controlled_popover_uses_the_current_bounds_on_mount_and_scroll() {
        #[derive(Default)]
        struct Scroller {
            show: bool,
            scroll: ScrollHandle,
        }
        impl Render for Scroller {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .id("list")
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(div().h(px(90.)))
                    .children(self.show.then(|| {
                        Popover::new("options")
                            .open(true)
                            .arrow(true)
                            .trigger(Button::new("trigger").label("Menu").debug_selector(|| "button".into()))
                            .content(|state, _, _| {
                                assert!(state.bounds().is_some());
                                div().size(px(48.)).debug_selector(|| "panel".into())
                            })
                    }))
                    .child(div().h(px(2000.)))
            }
        }
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = app.add_window_view(|_, _| Scroller::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let mut previous = None;
        for offset in [0., -40., -10.] {
            cx.update(|w, cx| {
                view.update(cx, |host, cx| {
                    host.show = true;
                    host.scroll.set_offset(point(px(0.), px(offset)));
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            let trigger = cx.debug_bounds("button").unwrap();
            let panel = cx.debug_bounds("panel").expect("panel visible on the first draw");
            assert_eq!(trigger.top(), px(90. + offset));
            let distance = panel.top() - trigger.bottom();
            assert!(distance > px(0.));
            assert_eq!(*previous.get_or_insert(distance), distance);
        }
    }

    #[test]
    fn pressing_in_the_empty_part_of_a_wide_host_dismisses_the_dropdown() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Host {
            control: Control::Dropdown,
            left: 20.,
            width: 240.,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for (x, open) in [(50., true), (170., false)] {
            cx.simulate_click(point(px(x), px(16.)), Modifiers::default());
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let nodes = crate::tests::accessibility_nodes(window);
                assert_eq!(nodes.values().any(|n| n["aria"]["role"] == "MenuItem"), open);
            });
        }
    }

    #[test]
    fn select_follows_its_field_and_width_in_the_same_frame() {
        check_placement(|cx| Control::Select(cx.new(|cx| SelectState::new(vec![SelectItem::new("a", "A")], None, cx))));
    }
}
