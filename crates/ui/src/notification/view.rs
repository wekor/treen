use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{PopupAction, Transition};

use super::{CONTEXT, Notification, NotificationList};
use crate::style::{LabelMetrics, theme_shadow};
use crate::{ActiveTheme as _, Button, ButtonVariants as _, Icon, IconName, Sizable as _, Size};

const TRAVEL: f32 = 96.;
const PEEK: usize = 3;

impl NotificationList {
    fn card(
        &self,
        id: usize,
        note: &Notification,
        leaving: bool,
        label: LabelMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = cx.theme();
        let icon = crate::alert::status_icon(note.kind);
        let words_color = if note.title.is_some() {
            t.muted_foreground
        } else {
            t.popover_foreground
        };
        let shadow = crate::style::drop_shadow_color(t);
        let group: SharedString = format!("toast-{id}").into();
        let live = if leaving {
            accesskit::Live::Off
        } else {
            accesskit::Live::Polite
        };
        let card = crate::alert::message_root(("toast", id), note.title.as_ref(), &note.message, live, window)
            .group(group.clone())
            .relative()
            .w_full()
            .flex()
            .items_center()
            .gap(t.space().s12)
            .p(t.space().s16)
            .rounded(t.radius().r18)
            .border_1()
            .border_color(t.border)
            .bg(t.popover)
            .text_color(t.popover_foreground)
            .text_size(label.text_size)
            .line_height(label.height)
            .occlude()
            .on_aux_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.is_middle_click() {
                    this.dismiss(id, window, cx);
                }
            }))
            .child(
                div()
                    .h(label.height)
                    .flex()
                    .items_center()
                    .flex_none()
                    .child(Icon::new(icon).with_size(Size::Medium)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when_some(note.title.clone(), |d, title| {
                        d.child(div().font_weight(FontWeight::MEDIUM).child(title))
                    })
                    .child(div().text_color(words_color).child(note.message.clone())),
            )
            .child(
                div()
                    .absolute()
                    .top(t.space().s4)
                    .right(t.space().s4)
                    .when(!self.focused, |d| d.invisible().group_hover(group, |s| s.visible()))
                    .child(
                        Button::new(("toast-close", id))
                            .ghost()
                            .xsmall()
                            .icon(IconName::X)
                            .disabled(leaving)
                            .accessibility_label(crate::tr("common.close"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.dismiss(id, window, cx);
                            })),
                    ),
            );
        let motion = t.motion_tokens();
        let time = if leaving {
            motion.duration_panel
        } else {
            motion.duration_enter
        };
        // The queue owns a fixed removal deadline, including for a partial entry.
        let shown = Transition::new(time).with_easing(motion.easing_standard).visibility(
            ("toast-visibility", id),
            !leaving,
            |duration, _| duration,
            window,
            cx,
        );
        // Fade the shadow faster than the card so it never shows through the content.
        theme_shadow(card.shadow_lg(), shadow.opacity(shown.0.powi(3)))
            .opacity(shown.0)
            .top(shown.interpolate(px(TRAVEL), px(0.)))
            .into_any_element()
    }
}

impl Render for NotificationList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI refreshes the window on focus changes, including on the first frame of the stack.
        let focused = self.focus.contains_focused(window, cx);
        if focused != self.focused {
            self.focused = focused;
            self.interaction_changed(cx);
        }
        if self.list.is_empty() {
            return div().absolute();
        }
        let expanded = self.hovered || self.focused;
        let metrics = cx.theme().metrics();
        let gap = metrics.notification_gap;
        let margin = cx.theme().space().s16;
        let room = window.viewport_size().width;
        let width = metrics.notification_width.min((room - margin * 2.).max(Pixels::ZERO));
        let right = if crate::overlay::narrow_window(window) {
            (room - width) * 0.5
        } else {
            margin
        };
        let mut height = px(0.);
        let motion = cx.theme().motion_tokens();
        let position = Transition::new(motion.duration_enter).with_easing(motion.easing_standard);
        let mut cards = Vec::with_capacity(self.list.items().len());
        let label = LabelMetrics::new(window, cx.theme());
        // Position from the newest up, then paint in reverse so it sits above the older cards.
        for (rank, item) in self.list.items().rev().enumerate() {
            let id = item.id;
            let visible = expanded || rank < PEEK;
            let offset = if expanded { height } else { gap * rank as f32 };
            let inset = if expanded {
                px(0.)
            } else {
                width * (0.05 * rank.min(PEEK - 1) as f32)
            };
            if visible {
                height = height.max(offset + item.value.height.get() + if expanded { gap } else { px(0.) });
            }
            let bottom = position.sample(("toast-bottom", id), offset, window, cx);
            let side = position.sample(("toast-side", id), inset, window, cx);
            let card = div()
                .id(("toast-item", id))
                .absolute()
                .bottom(bottom)
                .left(side)
                .right(side)
                .when(!visible, |d| d.invisible())
                .child(self.card(id, &item.value.note, item.is_exiting(), label, window, cx));
            cards.push(card);
        }
        if expanded {
            height -= gap;
        }
        let list = cx.weak_entity();
        let set_hovered = move |hovered: bool, cx: &mut App| {
            if let Some(list) = list.upgrade()
                && list.read(cx).hovered != hovered
            {
                list.update(cx, |this, cx| {
                    this.hovered = hovered;
                    this.interaction_changed(cx);
                    cx.notify();
                });
            }
        };
        let measured = cx.entity();
        let stack = div()
            .on_children_prepainted(move |bounds, _, cx| {
                // The cards are direct children in queue order. The hover surface comes last.
                let mut changed = false;
                for (item, bounds) in measured.read(cx).list.items().zip(bounds) {
                    let height = bounds.size.height;
                    changed |= item.value.height.replace(height) != height;
                }
                if changed {
                    cx.notify(measured.entity_id());
                }
            })
            .id("toasts")
            .role(Role::Region)
            .aria_label(crate::tr("common.notifications"))
            .absolute()
            .bottom(margin)
            .right(right)
            .w(width)
            .h(height)
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, action: &PopupAction, window, cx| {
                let id = this
                    .list
                    .items()
                    .rev()
                    .find(|item| !item.is_exiting())
                    .map(|item| item.id);
                if let Some(id) = id
                    && matches!(action, PopupAction::Dismiss)
                {
                    this.dismiss(id, window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .children(cards.into_iter().rev())
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // The card surfaces occlude one another. Test the entire stack, including its gaps.
                        let leave = set_hovered.clone();
                        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                            if phase.capture() {
                                leave(false, cx);
                            }
                        });
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() {
                                set_hovered(bounds.contains(&event.position), cx);
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            );
        div().absolute().inset_0().child(stack)
    }
}
