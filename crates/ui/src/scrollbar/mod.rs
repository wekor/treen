//! Shared scrollbars for containers, lists and tables. Each axis has its own track and visibility deadline.

mod scrollable;

pub use scrollable::ScrollableElement;

use std::panic::Location;
use std::time::{Duration, Instant};

use gpui::*;
use treen_base::{ScrollTarget, Scrollbar as ThumbInput, VirtualList};
use treen_theme::{ActiveTheme as _, PlatformStyle};

use crate::animation::toggle_phase;

/// Room below the last row for an expanded thumb and its inset.
pub(super) const HORIZONTAL_ROOM: Pixels = px(12.);

const TRACK: Pixels = px(16.);
const THUMB_WIDTH: Pixels = px(6.);
const INSET: Pixels = px(4.);

enum Corner {
    None,
    Shared,
    Table(ScrollTarget),
}

#[derive(Default)]
struct Activity {
    bar: ThumbInput,
    offset: Pixels,
    last_scroll: Option<Instant>,
    pending: Option<(Duration, Task<()>)>,
}

impl Activity {
    // At most one pending wake per axis, even during a long continuous gesture.
    fn scrolling(&mut self, offset: Pixels, idle: Duration, window: &Window, cx: &App) -> bool {
        let now = cx.background_executor().now();
        if offset != self.offset {
            self.offset = offset;
            self.last_scroll = Some(now);
        }
        let Some(last) = self.last_scroll else { return false };
        let remaining = idle.saturating_sub(now.saturating_duration_since(last));
        if remaining.is_zero() {
            self.pending = None;
            self.last_scroll = None;
            return false;
        }
        // Reuse an earlier wake during a gesture. A live theme change can shorten
        // the delay, so replace the task and cancel the old wake when it changes.
        if self
            .pending
            .as_ref()
            .is_none_or(|(delay, task)| *delay != idle || task.is_ready())
        {
            let view = window.current_view();
            let timer = cx.background_executor().timer(remaining);
            let task = window.spawn(cx, async move |cx| {
                timer.await;
                cx.update(|_, cx| cx.notify(view)).ok();
            });
            self.pending = Some((idle, task));
        }
        true
    }
}

/// A fixed overlay for an existing scroll viewport. Add it after the tracked child.
#[derive(IntoElement)]
#[must_use]
pub struct Scrollbar {
    id: ElementId,
    vertical: Option<ScrollTarget>,
    horizontal: Option<ScrollTarget>,
    auto_hide: Option<bool>,
}

impl Scrollbar {
    /// Follow a GPUI viewport or a uniform or measured list.
    #[track_caller]
    pub fn vertical(handle: impl Into<ScrollTarget>) -> Self {
        Self {
            id: ElementId::CodeLocation(*Location::caller()),
            vertical: Some(handle.into()),
            horizontal: None,
            auto_hide: None,
        }
    }

    /// Follow the horizontal offset of a GPUI viewport.
    #[track_caller]
    pub fn horizontal(handle: &ScrollHandle) -> Self {
        Self {
            id: ElementId::CodeLocation(*Location::caller()),
            vertical: None,
            horizontal: Some(handle.into()),
            auto_hide: None,
        }
    }

    /// Follow both axes, leaving the same gap at the corner when both overflow.
    #[track_caller]
    pub fn both(handle: &ScrollHandle) -> Self {
        Self {
            horizontal: Some(handle.into()),
            ..Self::vertical(handle)
        }
    }

    /// Override platform visibility for this overlay. Empty tracks always stay hidden.
    pub fn auto_hide(mut self, enabled: bool) -> Self {
        self.auto_hide = Some(enabled);
        self
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let both = self.horizontal.is_some() && self.vertical.is_some();
        let corner = || if both { Corner::Shared } else { Corner::None };
        div()
            .id(self.id)
            .absolute()
            .inset_0()
            .children(
                self.horizontal
                    .map(|x| bar(Axis::Horizontal, x, corner(), self.auto_hide)),
            )
            .children(self.vertical.map(|y| bar(Axis::Vertical, y, corner(), self.auto_hide)))
    }
}

/// The horizontal track starts after pinned columns. Only reserve the corner on actual overflow.
pub(super) fn horizontal(x: &ScrollHandle, leading: Pixels, y: Option<&VirtualList>) -> impl IntoElement {
    let corner = y.map_or(Corner::None, |y| Corner::Table(y.scroll()));
    bar(Axis::Horizontal, x.into(), corner, None).left(leading)
}

/// A fixed header sits outside the vertical viewport.
pub(super) fn vertical(y: impl Into<ScrollTarget>, top: Pixels, bottom: Pixels) -> impl IntoElement {
    bar(Axis::Vertical, y.into(), Corner::None, None)
        .top(top)
        .bottom(bottom)
}

fn bar(axis: Axis, handle: ScrollTarget, corner: Corner, auto_hide: Option<bool>) -> impl IntoElement + Styled {
    let track = div().absolute().bottom_0().right_0();
    let track = match axis {
        Axis::Horizontal => track.id("horizontal-bar").left_0().h(TRACK),
        Axis::Vertical => track.id("vertical-bar").top_0().w(TRACK),
    };
    track.child(
        canvas(
            move |mut track, window, cx| {
                let extent = handle.max_offset();
                if extent.along(axis) <= px(0.) {
                    return None;
                }
                // Keep the end gap stable as the thumb expands on hover.
                let gap = match corner {
                    Corner::Shared if extent.along(axis.invert()) > px(0.) => THUMB_WIDTH + INSET,
                    Corner::Table(y) if y.max_offset().y > px(0.) => TRACK,
                    _ => px(0.),
                };
                track.size = track.size.apply_along(axis, |length| length - gap);
                let (always, on_hover) = match (auto_hide, axis, PlatformStyle::platform()) {
                    (Some(hide), _, _) => (!hide, !hide),
                    (None, Axis::Horizontal, _) => (true, true),
                    (None, Axis::Vertical, PlatformStyle::Mac) => (false, !cx.should_auto_hide_scrollbars()),
                    (None, Axis::Vertical, PlatformStyle::Windows) => (!cx.should_auto_hide_scrollbars(), true),
                };
                let motion = cx.theme().motion_tokens().scrollbar;
                let (bar, visible) = window.with_global_id("activity".into(), |id, w| {
                    w.with_element_state(id, |state: Option<Activity>, w| {
                        let mut state = state.unwrap_or_default();
                        let visible = always
                            || state.scrolling(handle.offset().along(axis), motion.idle, w, cx)
                            || state.bar.active();
                        ((state.bar.clone(), visible), state)
                    })
                });
                let opacity = if always {
                    1.
                } else {
                    let fade = if visible { motion.show } else { motion.hide };
                    toggle_phase("visibility", visible, fade, window, cx).0
                };
                if !on_hover && !visible && opacity == 0. {
                    return None;
                }
                let expansion = toggle_phase("expand", bar.active(), motion.expand, window, cx);
                let theme = cx.theme();
                let thumb = bar.prepaint(axis, &handle, track, theme.metrics().scrollbar_min_thumb, window)?;
                let color = if bar.dragging() {
                    theme.ring
                } else if bar.active() {
                    theme.strong_border()
                } else {
                    theme.muted
                };
                let mut bounds = thumb.bounds();
                let width = expansion.interpolate(THUMB_WIDTH, px(8.));
                bounds.origin = bounds.origin.apply_along(axis.invert(), |p| p + TRACK - width - INSET);
                bounds.size = bounds.size.apply_along(axis.invert(), |_| width);
                Some((thumb, bounds, color.opacity(opacity)))
            },
            |_, state, window, _| {
                if let Some((thumb, bounds, color)) = state {
                    let radius = bounds.size.width.min(bounds.size.height) / 2.;
                    window.paint_quad(fill(bounds, color).corner_radii(radius));
                    thumb.bind(window);
                }
            },
        )
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::Scrollbar;
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle,
        StatefulInteractiveElement as _, Styled as _, Window, div, px,
    };
    use treen_theme::ActiveTheme as _;

    #[derive(Default)]
    struct TallList {
        handle: ScrollHandle,
        auto_hide: bool,
    }

    impl Render for TallList {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .size(px(200.))
                .child(
                    div()
                        .id("viewport")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.handle)
                        .child(div().h(px(10_000.))),
                )
                .child(Scrollbar::vertical(&self.handle).auto_hide(self.auto_hide))
        }
    }

    fn thumb(window: &mut Window, cx: &mut gpui::App) -> Option<(f32, f32)> {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window.painted_quads().into_iter().find_map(|quad| {
            let height = quad.bounds.size.height.as_f32() / scale;
            let color = quad.background.as_solid()?;
            (height == f32::from(cx.theme().metrics().scrollbar_min_thumb))
                .then_some((quad.bounds.size.width.as_f32() / scale, color.a))
        })
    }

    #[test]
    fn both_thumbs_leave_the_same_corner_gap_only_when_both_axes_overflow() {
        use gpui::point;

        struct View(ScrollHandle, f32, f32);
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .relative()
                    .size(px(200.))
                    .child(
                        div()
                            .id("viewport")
                            .size_full()
                            .overflow_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&self.0)
                            .child(div().w(px(self.1)).h(px(self.2))),
                    )
                    .child(Scrollbar::both(&self.0).auto_hide(false))
            }
        }

        for (width, height, expected) in [
            (800., 800., (Some(10.), Some(10.))),
            (800., 200., (Some(0.), None)),
            (200., 800., (None, Some(0.))),
        ] {
            let mut app = crate::tests::themed_app();
            let handle = ScrollHandle::new();
            let (_, cx) = app.add_window_view(|_, _| View(handle.clone(), width, height));
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let end = handle.max_offset();
                handle.set_offset(point(-end.x, -end.y));
                w.refresh();
                w.draw(cx).clear(cx);
                let mut gaps = (None, None);
                for q in w.painted_quads() {
                    if q.background.as_solid() != Some(cx.theme().muted) {
                        continue;
                    }
                    let bounds = q.bounds.map(|p| px(p.as_f32() / w.scale_factor()));
                    if bounds.size.width > bounds.size.height {
                        gaps.0 = Some((handle.bounds().right() - bounds.right()).as_f32());
                    } else {
                        gaps.1 = Some((handle.bounds().bottom() - bounds.bottom()).as_f32());
                    }
                }
                assert_eq!(gaps, expected);
            });
        }
    }

    #[test]
    fn the_theme_times_both_fades_and_thumb_expansion() {
        use gpui::point;
        use std::time::Duration;

        let mut app = crate::tests::themed_app();
        let ms = Duration::from_millis;
        app.update(|cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.scrollbar = treen_theme::ScrollbarMotion {
                show: ms(200),
                hide: ms(100),
                expand: ms(40),
                idle: ms(400),
            };
            config.resolve().unwrap().install(cx);
        });
        let handle = ScrollHandle::new();
        let (_, cx) = app.add_window_view(|_, _| TallList {
            handle: handle.clone(),
            auto_hide: true,
        });
        let clock = cx.executor();
        cx.update(|w, cx| {
            assert!(thumb(w, cx).is_none());
            handle.set_offset(point(px(0.), px(-100.)));
            thumb(w, cx);
        });
        clock.advance_clock(ms(100));
        cx.update(|w, cx| assert_eq!(thumb(w, cx), Some((6., 0.875))));
        clock.advance_clock(ms(100));
        cx.update(|w, cx| {
            assert_eq!(thumb(w, cx), Some((6., 1.)));
            w.simulate_mouse_move(point(px(194.), px(12.)), cx);
            thumb(w, cx);
        });
        clock.advance_clock(ms(40));
        cx.update(|w, cx| {
            assert_eq!(thumb(w, cx).unwrap().0, 8.);
            w.simulate_mouse_move(point(px(40.), px(12.)), cx);
            thumb(w, cx);
        });
        clock.advance_clock(ms(160));
        cx.update(|w, cx| assert_eq!(thumb(w, cx), Some((6., 1.))));
        clock.advance_clock(ms(50));
        cx.update(|w, cx| assert_eq!(thumb(w, cx), Some((6., 0.125))));
        clock.advance_clock(ms(50));
        cx.update(|w, cx| assert!(thumb(w, cx).is_none()));
    }

    #[test]
    fn changing_the_idle_period_replaces_the_pending_wake() {
        use gpui::point;
        use std::cell::Cell;
        use std::rc::Rc;
        use std::time::Duration;

        let mut app = crate::tests::themed_app();
        let handle = ScrollHandle::new();
        let (view, cx) = app.add_window_view(|_, _| TallList {
            handle: handle.clone(),
            auto_hide: true,
        });
        let clock = cx.executor();
        let wakes = Rc::new(Cell::new(0));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            thumb(w, cx);
            handle.set_offset(point(px(0.), px(-100.)));
            assert!(thumb(w, cx).is_some());
        });
        clock.advance_clock(Duration::from_millis(50));
        cx.update(|w, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.scrollbar.idle = Duration::from_millis(120);
            config.resolve().unwrap().install(cx);
            assert!(thumb(w, cx).is_some());
            let hits = wakes.clone();
            cx.observe(&view, move |_, _| hits.set(hits.get() + 1)).detach();
        });
        clock.advance_clock(Duration::from_millis(69));
        cx.update(|w, cx| assert!(thumb(w, cx).is_some()));
        assert_eq!(wakes.get(), 0);
        clock.advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(wakes.get(), 1);
        cx.update(|w, cx| assert!(thumb(w, cx).is_none()));
        clock.advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(wakes.get(), 1);
    }

    #[test]
    fn leaving_the_window_resets_the_thumb_without_a_final_move() {
        use gpui::{InputEvent as _, MouseExitEvent, point};

        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| TallList::default());
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            let width = |w: &mut Window, cx: &mut gpui::App| thumb(w, cx).expect("thumb").0;
            let position = point(px(194.), px(12.));
            assert_eq!(width(w, cx), 6.);
            w.simulate_mouse_move(position, cx);
            assert_eq!(width(w, cx), 8.);
            w.dispatch_event(
                MouseExitEvent {
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(width(w, cx), 6.);
        });
    }

    #[test]
    fn a_long_list_uses_the_current_minimum_thumb_length() {
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| TallList::default());
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            for height in [48., 66.] {
                let mut config = treen_theme::ThemeConfig::default();
                config.tokens.metrics.scrollbar_min_thumb = px(height);
                config.resolve().unwrap().install(cx);
                w.refresh();
                w.draw(cx).clear(cx);
                assert!(
                    w.painted_quads()
                        .iter()
                        .any(|q| q.background.as_solid() == Some(cx.theme().muted)
                            && q.bounds.size.height.as_f32() / w.scale_factor() == height)
                );
            }
        });
    }
}
