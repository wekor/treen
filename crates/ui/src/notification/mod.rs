//! Per-window notifications. GPUI redraws motion, while a single timer owns the next queue deadline.

mod view;

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use gpui::*;
use treen_base::{PopupAction, ToastQueue};

use treen_theme::StatusColor;

use crate::{ActiveTheme as _, overlay::WindowLayers};

const STAY: Duration = Duration::from_secs(5);
const MOST: usize = 10;
const CONTEXT: &str = "TreenNotifications";

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", PopupAction::Dismiss, Some(CONTEXT))]);
}

/// A message with a severity and an optional heading.
#[derive(Clone)]
pub struct Notification {
    kind: StatusColor,
    title: Option<SharedString>,
    message: SharedString,
}

impl Notification {
    fn of(kind: StatusColor, message: impl Into<SharedString>) -> Self {
        Self {
            kind,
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
}

struct Card {
    note: Notification,
    height: Cell<Pixels>,
}

pub(crate) struct NotificationList {
    list: ToastQueue<Card>,
    focus: FocusHandle,
    restore: Option<WeakFocusHandle>,
    hovered: bool,
    focused: bool,
    timer: Option<(Instant, Task<()>)>,
}

/// Show a notification at the bottom right, centered in narrow windows.
pub fn push_notification(window: &mut Window, note: Notification, cx: &mut App) {
    let toasts = match WindowLayers::get(window, cx).and_then(|l| l.toasts.clone()) {
        Some(toasts) => toasts,
        None => {
            let toasts = cx.new(NotificationList::new);
            WindowLayers::for_window(window, cx).toasts = Some(toasts.clone());
            window.refresh();
            toasts
        }
    };
    toasts.update(cx, |t, cx| {
        if !t.focus.contains_focused(window, cx) {
            t.restore = window.focused(cx).map(|handle| handle.downgrade());
        }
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

/// Keep the list mounted even when empty so future messages only invalidate the list.
pub fn notification_list(window: &Window, cx: &App) -> Option<AnyElement> {
    Some(WindowLayers::get(window, cx)?.toasts.clone()?.into_any_element())
}

fn exit_duration(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        cx.theme().motion_tokens().duration_panel
    }
}

impl NotificationList {
    fn new(cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        Self {
            list: ToastQueue::new(MOST, STAY),
            focus,
            restore: None,
            hovered: false,
            focused: false,
            timer: None,
        }
    }

    fn interaction_changed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.list.advance(now, exit_duration(cx));
        self.list.set_paused(self.hovered || self.focused, now);
        self.schedule(cx);
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        if self.list.is_empty() {
            self.hovered = false;
            self.focused = false;
            self.list.set_paused(false, cx.background_executor().now());
            self.restore = None;
        }
        let Some(deadline) = self.list.next_deadline() else {
            self.timer = None;
            return;
        };
        if self.timer.as_ref().is_some_and(|(at, _)| *at == deadline) {
            return;
        }
        let delay = deadline.saturating_duration_since(cx.background_executor().now());
        let timer = cx.background_executor().timer(delay);
        let task = cx.spawn(async move |this, cx| {
            timer.await;
            _ = this.update(cx, |t, cx| {
                t.timer = None;
                t.list.advance(cx.background_executor().now(), exit_duration(cx));
                t.schedule(cx);
                cx.notify();
            });
        });
        self.timer = Some((deadline, task));
    }

    fn dismiss(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.list.dismiss(id, cx.background_executor().now(), exit_duration(cx)) {
            return;
        }
        if self.focus.contains_focused(window, cx) {
            if self.list.items().any(|item| !item.is_exiting()) {
                self.focus.focus(window, cx);
            } else if let Some(handle) = self.restore.take().and_then(|f| f.upgrade()) {
                handle.focus(window, cx);
            } else {
                window.blur(cx);
            }
        }
        self.schedule(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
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
        WindowLayers::get(window, cx).unwrap().toasts.clone().unwrap()
    }

    #[test]
    fn notifications_have_one_complete_name_after_late_accessibility_activation() {
        use crate::tests::{accessibility_nodes, themed_app};
        use gpui::{Context, IntoElement, ParentElement as _, Render, div};
        struct Host;
        impl Render for Host {
            fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div().children(notification_list(w, cx))
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Host);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            push_notification(w, Notification::success("Saved").title("Project"), cx);
            push_notification(w, Notification::info("Ready").title("Old").title(""), cx);
            push_notification(w, Notification::warning("").title("Warning"), cx);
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
            assert_eq!(names, ["Project\nSaved", "Ready", "Warning"]);
            assert!(!nodes.values().any(|n| {
                let a = &n["aria"];
                a["role"] == "Alert" || a["label"] == "Project" || a["label"] == "Saved"
            }));
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Region" && n["aria"]["label"] == crate::tr("common.notifications"))
            );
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
                list.read(cx).focus.clone().focus(w, cx);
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
            let button = MouseButton::Middle;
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
            render(w, cx);
            assert!(list.read(cx).list.is_empty());
            assert!(list.read(cx).timer.is_none());
            assert!(!list.read(cx).focus.is_focused(w));
        })
        .unwrap();
    }

    #[test]
    fn escape_during_entry_starts_the_exit_at_the_visible_position() {
        use crate::ActiveTheme as _;

        let (mut app, handle) = window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(false);
            push_notification(w, Notification::success("Saved").title("Project"), cx);
            render(w, cx);
            toasts(w, cx).read(cx).focus.clone().focus(w, cx);
            render(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        app.advance_clock(Duration::from_millis(120));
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
            assert!(before.1 > 0. && before.1 < 1.);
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
                        list.read(cx).focus.clone().focus(w, cx);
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
            stack.read(cx).focus.clone().focus(w, cx);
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
