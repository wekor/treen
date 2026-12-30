//! Per-window notifications. Each position shares one timer across its stack.

mod view;

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use gpui::*;
use treen_base::{PopupAction, ToastFocus, ToastQueue};

use treen_theme::StatusColor;

use crate::{ActiveTheme as _, overlay::WindowLayers};

const STAY: Duration = Duration::from_secs(5);
const MOST: usize = 10;
const CONTEXT: &str = "TreenNotifications";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", PopupAction::Dismiss, Some(CONTEXT))]);
}

/// A physical position in the window, independent of open dialogs and sheets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationPosition {
    /// At the top left, expanding downward.
    TopLeft,
    /// Centered along the top edge.
    TopCenter,
    /// At the top right, expanding downward.
    TopRight,
    /// Centered on both axes.
    Center,
    /// At the bottom left, expanding upward.
    BottomLeft,
    /// Centered along the bottom edge.
    BottomCenter,
    /// At the bottom right, expanding upward.
    #[default]
    BottomRight,
}

/// A message with a severity and an optional heading.
#[derive(Clone)]
pub struct Notification {
    kind: StatusColor,
    position: Option<NotificationPosition>,
    title: Option<SharedString>,
    message: SharedString,
}

impl Notification {
    fn of(kind: StatusColor, message: impl Into<SharedString>) -> Self {
        Self {
            kind,
            position: None,
            title: None,
            message: message.into(),
        }
    }

    /// Create an informational notification.
    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::of(StatusColor::Info, message)
    }

    /// Create a success notification.
    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::of(StatusColor::Success, message)
    }

    /// Create a warning notification.
    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::of(StatusColor::Warning, message)
    }

    /// Create an error notification.
    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::of(StatusColor::Destructive, message)
    }

    /// Set the heading of the notification, or clear it with an empty string.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let title = title.into();
        self.title = (!title.is_empty()).then_some(title);
        self
    }

    /// Override the window default for this message only.
    pub fn position(mut self, position: NotificationPosition) -> Self {
        self.position = Some(position);
        self
    }
}

struct Card {
    note: Notification,
    height: Cell<Pixels>,
}

pub(crate) struct NotificationList {
    position: NotificationPosition,
    list: ToastQueue<Card>,
    focus: ToastFocus,
    hovered: bool,
    focused: bool,
    timer: Option<(Instant, Task<()>)>,
}

/// Set the position for future notifications in this window. Pass `None` to restore
/// the adaptive default. Existing messages keep their position.
pub fn set_notification_position(window: &Window, position: impl Into<Option<NotificationPosition>>, cx: &mut App) {
    WindowLayers::for_window(window, cx).notification_position = position.into();
}

/// Show a notification above the window's overlays. The default is bottom right,
/// or bottom center in a narrow window. Each position has its own stack.
pub fn push_notification(window: &mut Window, mut note: Notification, cx: &mut App) {
    let layers = WindowLayers::get(window, cx);
    note.position = note.position.or_else(|| layers?.notification_position);
    let position = note.position.unwrap_or_default();
    let toasts = layers
        .and_then(|layers| layers.toasts.iter().find(|list| list.read(cx).position == position))
        .cloned()
        .unwrap_or_else(|| {
            let toasts = cx.new(|cx| NotificationList::new(position, cx));
            WindowLayers::for_window(window, cx).toasts.push(toasts.clone());
            window.refresh();
            toasts
        });
    toasts.update(cx, |t, cx| {
        let now = cx.background_executor().now();
        t.list.advance(now, exit_duration(cx));
        t.list.push(
            Card {
                note,
                height: Cell::default(),
            },
            now,
        );
        t.schedule(cx);
        cx.notify();
    });
}

/// Keep each stack mounted so subsequent messages only invalidate their own view.
pub fn notification_list(window: &Window, cx: &App) -> Option<AnyElement> {
    match WindowLayers::get(window, cx)?.toasts.as_slice() {
        [] => None,
        [list] => Some(list.clone().into_any_element()),
        lists => Some(
            div()
                .absolute()
                .inset_0()
                .children(lists.iter().cloned())
                .into_any_element(),
        ),
    }
}

fn exit_duration(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        cx.theme().motion_tokens().duration_panel
    }
}

impl NotificationList {
    fn new(position: NotificationPosition, cx: &mut Context<Self>) -> Self {
        Self {
            position,
            list: ToastQueue::new(MOST, STAY),
            focus: ToastFocus::new(cx),
            hovered: false,
            focused: false,
            timer: None,
        }
    }

    fn interaction_changed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.list
            .update_interaction(self.hovered, self.focused, now, exit_duration(cx));
        self.schedule(cx);
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        if self.list.is_empty() {
            self.hovered = false;
            self.focused = false;
            self.list.set_paused(false, cx.background_executor().now());
        }
        let Some(deadline) = self.list.next_deadline() else {
            self.timer = None;
            return;
        };
        // Evicting the oldest card can move the deadline later. Keep the earlier
        // wakeup and check the remaining cards then.
        if self.timer.as_ref().is_some_and(|(at, _)| *at <= deadline) {
            return;
        }
        let delay = deadline.saturating_duration_since(cx.background_executor().now());
        let timer = cx.background_executor().timer(delay);
        let task = cx.spawn(async move |this, cx| {
            timer.await;
            _ = this.update(cx, |t, cx| {
                t.timer = None;
                let now = cx.background_executor().now();
                if t.list.next_deadline().is_some_and(|at| at <= now) {
                    t.list.advance(now, exit_duration(cx));
                    cx.notify();
                }
                t.schedule(cx);
            });
        });
        self.timer = Some((deadline, task));
    }

    fn dismiss(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.list.dismiss(id, cx.background_executor().now(), exit_duration(cx)) {
            return;
        }
        self.focus
            .after_dismiss(self.list.latest_active().is_some(), window, cx);
        self.schedule(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    mod positions;
    mod timers;

    use super::{MOST, Notification, NotificationList, STAY, WindowLayers, notification_list, push_notification};
    use gpui::{
        App, EmptyView, Entity, HeadlessAppContext, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent,
        MouseUpEvent, NoopTextSystem, Window, point, px, size,
    };
    use std::sync::Arc;
    use std::time::Duration;

    fn render(window: &mut Window, cx: &mut App) {
        window.refresh();
        window.draw(cx).clear(cx);
    }

    fn toasts(window: &Window, cx: &App) -> Entity<NotificationList> {
        WindowLayers::get(window, cx).unwrap().toasts.first().unwrap().clone()
    }

    struct Host;
    impl gpui::Render for Host {
        fn render(&mut self, w: &mut Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
            use gpui::{ParentElement as _, Styled as _, div};
            div()
                .size_full()
                .children(crate::modal_layers(w, cx))
                .children(notification_list(w, cx))
        }
    }

    #[test]
    fn notifications_have_one_complete_name_after_late_accessibility_activation() {
        use crate::tests::{accessibility_nodes, themed_app};
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Host);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            push_notification(w, Notification::success("Saved").title("Project"), cx);
            push_notification(
                w,
                Notification::info("Ready")
                    .title("Old")
                    .title("")
                    .position(crate::NotificationPosition::TopLeft),
                cx,
            );
            push_notification(w, Notification::warning("").title("Warning"), cx);
            // The first message is now behind the three visible cards.
            push_notification(w, Notification::info("Uploaded"), cx);
            push_notification(w, Notification::info("Synced"), cx);
            render(w, cx);
            render(w, cx);
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            render(w, cx);
            let nodes = accessibility_nodes(w);
            let mut names = nodes
                .values()
                .map(|n| &n["aria"])
                .filter(|a| a["role"] == "Status")
                .map(|a| a["label"].as_str().expect("notification name"))
                .collect::<Vec<_>>();
            names.sort_unstable();
            assert_eq!(names, ["Project\nSaved", "Ready", "Synced", "Uploaded", "Warning"]);
            assert!(!nodes.values().any(|n| {
                let a = &n["aria"];
                a["role"] == "Alert" || a["label"] == "Project" || a["label"] == "Saved"
            }));
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Region" && n["aria"]["label"] == crate::tr("common.notifications"))
            );
            crate::open_sheet(w, cx, |sheet, _, _| sheet.title("Details"));
            render(w, cx);
            let nodes = accessibility_nodes(w);
            assert!(nodes.values().any(|n| n["aria"]["role"] == "Dialog"));
            assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Status").count(), 5);
        });
    }

    #[test]
    fn a_paused_burst_is_bounded_and_clearing_another_window_leaves_it_alone() {
        let mut app = crate::tests::themed_app();
        let first = app.add_empty_window().update(|window, cx| {
            push_notification(window, Notification::info("first"), cx);
            toasts(window, cx).update(cx, |t, cx| {
                t.hovered = true;
                t.interaction_changed(cx);
            });
            for i in 1..2 * MOST {
                push_notification(window, Notification::info(i.to_string()), cx);
            }
            toasts(window, cx)
        });
        let weak = app.add_empty_window().update(|window, cx| {
            assert!(notification_list(window, cx).is_none());
            push_notification(window, Notification::info("other"), cx);
            let weak = toasts(window, cx).downgrade();
            crate::clear_overlays(window, cx);
            assert!(notification_list(window, cx).is_none());
            weak
        });
        assert!(weak.upgrade().is_none());
        app.update(|cx| {
            let t = first.read(cx);
            assert!(t.timer.is_none());
            assert!(t.list.items().map(|item| item.id).eq(MOST..2 * MOST));
        });
    }

    fn window() -> (HeadlessAppContext, gpui::AnyWindowHandle) {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        let handle = app
            .open_window(size(px(800.), px(600.)), crate::init(|_, _| EmptyView))
            .unwrap();
        (app, handle.into())
    }

    fn click(w: &mut Window, button: MouseButton, position: gpui::Point<gpui::Pixels>, cx: &mut App) {
        w.dispatch_event(
            MouseDownEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseUpEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    }

    #[test]
    fn notifications_paint_and_receive_clicks_above_an_open_sheet() {
        use crate::ActiveTheme as _;
        use gpui::{Styled as _, div};

        let (mut app, handle) = window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            crate::open_sheet(w, cx, |sheet, _, _| {
                sheet.w(px(480.)).title("Project").footer(div().h(px(64.)))
            });
            render(w, cx);
            push_notification(w, Notification::success("Saved"), cx);
            render(w, cx);
            render(w, cx);

            let quads = w.painted_quads();
            let surface = |width| {
                quads
                    .iter()
                    .find(|q| {
                        q.background.as_solid() == Some(cx.theme().popover)
                            && px(q.bounds.size.width.as_f32() / w.scale_factor()) == width
                    })
                    .expect("painted surface")
            };
            let card = surface(cx.theme().metrics().notification_width);
            let sheet = surface(px(480.));
            assert!(card.order > sheet.order);
            assert_eq!(card.bounds.bottom().as_f32() / w.scale_factor(), 600. - 16.);
            assert_eq!(card.bounds.right().as_f32() / w.scale_factor(), 800. - 16.);
            let center = card.bounds.center().map(|p| px(p.as_f32() / w.scale_factor()));
            click(w, MouseButton::Middle, center, cx);
            assert!(toasts(w, cx).read(cx).list.is_empty());
            assert!(crate::overlay::active_sheet(w, cx).is_some());
        })
        .unwrap();
    }

    #[test]
    fn keyboard_and_middle_click_dismiss_one_card_at_a_time_with_reduced_motion() {
        let (mut app, handle) = window();
        let list = app
            .update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(true);
                push_notification(w, Notification::warning("First"), cx);
                push_notification(w, Notification::info("Second"), cx);
                render(w, cx);
                render(w, cx);
                let list = toasts(w, cx);
                list.read(cx).focus.handle.clone().focus(w, cx);
                render(w, cx);
                list
            })
            .unwrap();
        app.run_until_parked();
        app.update_window(handle, |_, w, cx| {
            render(w, cx);
            assert!(list.read(cx).focused);
            assert!(list.read(cx).timer.is_none());
            w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
            render(w, cx);
            assert_eq!(list.read(cx).list.items().len(), 1);
            assert_eq!(list.read(cx).list.items().next().unwrap().id, 0);
            let position = point(px(600.), w.viewport_size().height - px(36.));
            click(w, MouseButton::Middle, position, cx);
            render(w, cx);
            assert!(list.read(cx).list.is_empty());
            assert!(list.read(cx).timer.is_none());
            assert!(!list.read(cx).focus.handle.is_focused(w));
        })
        .unwrap();
    }

    #[test]
    fn escape_during_entry_starts_the_exit_at_the_visible_position() {
        // Reverse once during the surface fade and once during the shadow fade.
        check_entry_reversal(Duration::from_millis(60), false);
        check_entry_reversal(Duration::from_millis(120), true);
    }

    fn check_entry_reversal(elapsed: Duration, opaque: bool) {
        use crate::ActiveTheme as _;

        let (mut app, handle) = window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(false);
            push_notification(w, Notification::success("Saved").title("Project"), cx);
            render(w, cx);
            toasts(w, cx).read(cx).focus.handle.clone().focus(w, cx);
            render(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(elapsed);
        app.update_window(handle, |_, w, cx| {
            let card = |w: &Window, cx: &App| {
                let width = f32::from(cx.theme().metrics().notification_width);
                w.painted_quads()
                    .iter()
                    .find_map(|quad| {
                        let color = quad.background.as_solid()?;
                        (color == cx.theme().popover.opacity(color.a)
                            && quad.bounds.size.width.as_f32() / w.scale_factor() == width)
                            .then_some((quad.bounds.origin.y, color.a))
                    })
                    .expect("notification background")
            };
            render(w, cx);
            let before = card(w, cx);
            assert!(before.1 > 0.);
            assert_eq!(before.1 == 1., opaque);
            w.dispatch_keystroke(gpui::Keystroke::parse("escape").unwrap(), cx);
            render(w, cx);
            assert!(toasts(w, cx).read(cx).list.items().next().unwrap().is_exiting());
            assert_eq!(card(w, cx), before);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(treen_theme::Motion::default().duration_panel);
        app.run_until_parked();
        app.update_window(handle, |_, w, cx| assert!(toasts(w, cx).read(cx).list.is_empty()))
            .unwrap();
    }

    #[test]
    fn hovering_pauses_the_deadline_and_leaving_resumes_it_without_polling() {
        let (mut app, handle) = window();
        let list = app
            .update_window(handle, |_, w, cx| {
                push_notification(w, Notification::success("Saved").title("Project"), cx);
                render(w, cx);
                render(w, cx);
                toasts(w, cx)
            })
            .unwrap();
        let hover = |app: &mut HeadlessAppContext, inside| {
            app.update_window(handle, |_, w, cx| {
                let position = point(px(if inside { 600. } else { 30. }), w.viewport_size().height - px(36.));
                w.dispatch_event(
                    MouseMoveEvent {
                        position,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
                render(w, cx);
                assert_eq!(list.read(cx).hovered, inside);
                assert_eq!(list.read(cx).timer.is_none(), inside);
            })
            .unwrap();
            app.run_until_parked();
        };
        app.run_until_parked();
        app.advance_clock(Duration::from_secs(3));
        hover(&mut app, true);
        app.advance_clock(STAY * 2);
        hover(&mut app, false);
        app.advance_clock(Duration::from_millis(1999));
        app.run_until_parked();
        app.update(|cx| assert!(!list.read(cx).list.items().next().unwrap().is_exiting()));
        app.advance_clock(Duration::from_millis(2));
        app.run_until_parked();
        app.update(|cx| assert!(list.read(cx).list.items().next().unwrap().is_exiting()));
        app.advance_clock(treen_theme::Motion::default().duration_panel);
        app.run_until_parked();
        app.update(|cx| {
            assert!(list.read(cx).list.is_empty());
            assert!(list.read(cx).timer.is_none());
        });
    }

    #[test]
    fn leaving_the_window_resumes_the_timer_unless_the_stack_has_focus() {
        let (mut app, handle) = window();
        let list = app
            .update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(true);
                push_notification(w, Notification::info("Saved"), cx);
                render(w, cx);
                render(w, cx);
                let list = toasts(w, cx);
                let position = point(px(600.), w.viewport_size().height - px(36.));
                for focused in [true, false] {
                    if focused {
                        list.read(cx).focus.handle.clone().focus(w, cx);
                    } else {
                        w.blur(cx);
                    }
                    w.simulate_mouse_move(position, cx);
                    render(w, cx);
                    assert!(list.read(cx).hovered);
                    assert!(list.read(cx).timer.is_none());
                    w.dispatch_event(
                        gpui::MouseExitEvent {
                            position,
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                    render(w, cx);
                    assert!(!list.read(cx).hovered);
                    assert_eq!(list.read(cx).timer.is_none(), focused);
                }
                list
            })
            .unwrap();
        app.run_until_parked();
        app.advance_clock(STAY * 2);
        app.run_until_parked();
        app.update(|cx| assert!(list.read(cx).list.is_empty()));
    }

    #[test]
    fn expanded_stack_respects_individual_card_heights_in_paint_order() {
        use crate::ActiveTheme as _;

        let (mut app, handle) = window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            for note in [
                Notification::info("First"),
                Notification::info("Second").title("Title"),
                Notification::info("Third"),
                Notification::info("Fourth").title("Title"),
            ] {
                push_notification(w, note, cx);
            }
            render(w, cx);
            let stack = toasts(w, cx);
            stack.read(cx).focus.handle.clone().focus(w, cx);
            render(w, cx);
            render(w, cx);

            let metrics = cx.theme().metrics();
            let mut cards = w
                .painted_quads()
                .into_iter()
                .filter(|q| q.background.as_solid() == Some(cx.theme().popover))
                .map(|q| q.bounds.map(|v| px(v.as_f32() / w.scale_factor())))
                .filter(|b| b.size.width == metrics.notification_width)
                .collect::<Vec<_>>();
            cards.sort_by_key(|b| b.top());
            cards.dedup();
            assert_eq!(cards.len(), 4);
            assert_eq!(cards[3].bottom(), w.viewport_size().height - px(16.));
            assert_eq!(cards[3].right(), w.viewport_size().width - px(16.));
            assert!(cards[3].size.height > cards[2].size.height);
            for pair in cards.windows(2) {
                assert_eq!(pair[1].top(), pair[0].bottom() + metrics.notification_gap);
            }
        })
        .unwrap();
    }

    #[test]
    fn visible_notifications_follow_the_themed_width_gap_and_radius() {
        use treen_theme::{ActiveTheme as _, ThemeConfig};

        let (mut app, handle) = window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            push_notification(w, Notification::info("First"), cx);
            push_notification(w, Notification::info("Second"), cx);
            for (width, gap, radius) in [(320., 10., 18.), (240., 18., 12.5)] {
                let mut config = ThemeConfig::default();
                config.tokens.metrics.notification_width = px(width);
                config.tokens.metrics.notification_gap = px(gap);
                config.tokens.radius.r18 = px(radius);
                config.resolve().unwrap().install(cx);
                render(w, cx);
                render(w, cx);
                let cards = w.painted_quads();
                let corners = gpui::Corners::all(px(radius)).scale(w.scale_factor());
                let first = f32::from(w.viewport_size().height - cx.theme().space().s16);
                for (bottom, expected) in [(first, width), (first - gap, width * 0.9)] {
                    assert!(
                        cards.iter().any(|q| {
                            q.background.as_solid() == Some(cx.theme().popover)
                                && q.bounds.bottom().as_f32() / w.scale_factor() == bottom
                                && q.bounds.size.width.as_f32() / w.scale_factor() == expected
                                && q.corner_radii == corners
                        }),
                        "missing card at bottom {bottom} with width {expected} and radius {radius}"
                    );
                }
            }
        })
        .unwrap();
    }
}
