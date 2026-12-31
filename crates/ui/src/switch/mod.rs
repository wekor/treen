//! Controlled switch with keyboard focus and caller-owned state.

use std::{rc::Rc, time::Duration};

use crate::animation::toggle_phase;
use crate::style::{BORDER_WIDTH, LabelMetrics, control_shadow};
use crate::{ActiveTheme as _, field::choice};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

use treen_base::OnToggle;

/// On or off.
#[derive(IntoElement)]
#[must_use]
pub struct Switch {
    id: ElementId,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    tooltip_delay: Option<Duration>,
    name: Option<SharedString>,
    checked: bool,
    small: bool,
    disabled: bool,
    on_change: Option<OnToggle>,
}

impl Switch {
    /// Create a switch with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            tooltip: None,
            tooltip_delay: None,
            name: None,
            checked: false,
            small: false,
            disabled: false,
            on_change: None,
        }
    }

    /// Use the 24 by 14 pixel track with a 12 pixel thumb.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Supply the current on or off state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Prevent activation of the switch.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Place a clickable label beside the track. It also names the switch by default.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a hint when the pointer hovers or the control receives keyboard focus.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Override the initial pointer delay for this switch.
    pub fn tooltip_show_delay(mut self, delay: Duration) -> Self {
        self.tooltip_delay = Some(delay);
        self
    }

    /// Override the accessible name without changing the visible label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// Propose the next checked state on activation. Setting the state does not emit a request.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut control = treen_base::switch(self.id.clone(), self.checked, self.on_change);
        control = control.when_some(self.tooltip.clone(), |c, text| {
            let c = c.when_some(self.tooltip_delay, crate::Pressable::tooltip_show_delay);
            crate::tooltip::attach(c, text, window, cx)
        });
        let options = crate::field::control_state(false, self.disabled, false);
        let ringed = !self.disabled && choice::focus_visible(&mut control, window, cx);
        let (width, height, diameter) = if self.small {
            (px(24.), px(14.), px(12.))
        } else {
            (px(32.), px(18.4), px(16.))
        };
        let travel = width - BORDER_WIDTH * 2. - diameter;
        let duration = cx.theme().motion_tokens().duration_normal;
        let phase = toggle_phase((self.id, "thumb"), self.checked, duration, window, cx);
        let x = phase.interpolate(Pixels::ZERO, travel);
        let t = cx.theme();
        let thumb = if self.checked {
            t.primary_foreground
        } else {
            t.background
        };
        let control = control
            .disabled(self.disabled)
            .map(|root| crate::field::feedback(root, options))
            .when_some(
                self.name
                    .or_else(|| self.label.clone())
                    .or_else(crate::field::control_name)
                    .or_else(|| self.tooltip.clone()),
                |s, label| s.accessibility_label(label),
            )
            .flex_none()
            .when(!self.disabled, |s| s.cursor_pointer())
            .when(self.disabled, |s| {
                s.opacity(t.tokens().disabled_opacity).cursor_not_allowed()
            });
        let track = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let radius = diameter * 0.5;
                let center = point(bounds.left() + BORDER_WIDTH + x + radius, bounds.center().y);
                let circle = Bounds::centered_at(center, size(diameter, diameter));
                // Match GPUI's solid background at the antialiased edge.
                window.paint_quad(fill(circle, thumb).corner_radii(radius).border_color(thumb.opacity(0.)));
            },
        )
        .flex_none()
        .w(width)
        .h(height)
        .rounded_full()
        .border(BORDER_WIDTH)
        .border_color(if options.invalid {
            t.destructive
        } else if ringed {
            t.ring
        } else {
            gpui::transparent_black()
        })
        .bg(if self.checked { t.primary } else { t.input })
        .shadow(control_shadow(ringed, cx));
        let control = match self.label {
            Some(label) => {
                let metrics = LabelMetrics::new(window, t);
                choice::row(control, track.mt(metrics.mark_margin(height)), Some(label), metrics, cx)
            }
            None => control.child(track),
        };
        RenderOnce::render(control, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::Switch;
    use crate::tests::{accessibility_nodes, press, themed_app};
    use gpui::{Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, point, px};

    #[test]
    fn both_thumb_sizes_stop_one_pixel_inside_the_track() {
        struct Tracks;
        impl Render for Tracks {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(Switch::new("off"))
                    .child(Switch::new("on").checked(true))
                    .child(Switch::new("small-off").small())
                    .child(Switch::new("small-on").small().checked(true))
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Tracks);
        cx.update(|window, cx| {
            cx.set_reduce_motion(true);
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            for (diameter, width) in [(16., 32.), (12., 24.)] {
                let mut positions: Vec<_> = quads
                    .iter()
                    .filter(|q| q.corner_radii.top_left.as_f32() == diameter * scale * 0.5)
                    .map(|q| px(q.bounds.left().as_f32() / scale))
                    .collect();
                positions.sort_unstable();
                positions.dedup();
                assert_eq!(positions, [px(1.), px(width - diameter - 1.)]);
            }
        });
    }

    #[test]
    fn accessible_label_and_track_share_one_switch_and_one_activation() {
        struct Host(Vec<bool>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div().w(px(220.)).child(
                    Switch::new("sync")
                        .label("Synchronize changes")
                        .accessibility_label("Sync files")
                        .on_change(cx.listener(|host, &next, _, _| host.0.push(next))),
                )
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, _| Host(Vec::new()));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let switches: Vec<_> = nodes.values().filter(|n| n["aria"]["role"] == "Switch").collect();
            assert_eq!(switches.len(), 1);
            assert_eq!(switches[0]["aria"]["label"], "Sync files");
        });
        for x in [70., 10.] {
            cx.simulate_click(point(px(x), px(9.)), Modifiers::default());
        }
        press(cx, "space");
        cx.update(|_, cx| assert_eq!(host.read(cx).0, [true, true, true]));
    }
}
