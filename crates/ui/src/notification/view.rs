use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{Toast, Transition};

use super::{CONTEXT, Card, NotificationList, NotificationPosition, WindowLayers};
use crate::style::{LabelMetrics, theme_shadow};
use crate::{ActiveTheme as _, Button, ButtonVariants as _, Icon, IconName, Sizable as _, Size};

const TRAVEL: f32 = 96.;
const PEEK: usize = 3;
// GPUI scopes the hitbox to each card during paint, but retains every distinct group name.
const CARD_GROUP: &str = "treen-notification";

impl NotificationPosition {
    fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    fn layer(self, stack: Stateful<Div>, margin: Pixels, window: &Window) -> Div {
        use NotificationPosition::*;

        let layer = crate::overlay::notification_layer(stack).flex().flex_col().p(margin);
        let layer = match self {
            TopLeft | BottomLeft => layer.items_start(),
            TopCenter | Center | BottomCenter => layer.items_center(),
            TopRight | BottomRight => layer.items_end(),
        };
        match self {
            TopLeft | TopCenter | TopRight => layer
                .pt(margin + crate::title_bar::caption_height(window))
                .justify_start(),
            Center => layer.justify_center(),
            BottomLeft | BottomCenter | BottomRight => layer.justify_end(),
        }
    }
}

impl NotificationList {
    // Reserve space only for stacks sharing this edge. A middle column stays
    // centered even when just one of its neighbors is occupied.
    fn columns(&self, window: &Window, cx: &Context<Self>) -> f32 {
        use NotificationPosition::*;

        let Some(layers) = WindowLayers::get(window, cx) else {
            return 1.;
        };
        let mut columns = 1.;
        if self.position != Center {
            for other in &layers.toasts {
                if other.entity_id() == cx.entity_id() {
                    continue;
                }
                let other = other.read(cx);
                if other.list.is_empty()
                    || other.position == Center
                    || self.position.is_top() != other.position.is_top()
                {
                    continue;
                }
                if matches!(self.position, TopCenter | BottomCenter)
                    || matches!(other.position, TopCenter | BottomCenter)
                {
                    return 3.;
                }
                columns = 2.;
            }
        }
        columns
    }

    fn card(
        &self,
        item: &Toast<Card>,
        visible: bool,
        label: LabelMetrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = item.id;
        let leaving = item.is_exiting();
        let motion = cx.theme().motion_tokens();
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
        // Keep the measured slot and animation progress so expanding the stack
        // reveals older cards in place without replaying their entrance.
        let height = item.value.height.get();
        if !visible && height > Pixels::ZERO && !window.is_a11y_active() {
            return div().h(height).into_any_element();
        }
        let note = &item.value.note;
        let t = cx.theme();
        let icon = crate::icon::status_icon(note.kind);
        let text = div().flex_1().min_w_0().min_h(label.height);
        let text = match &note.title {
            Some(title) => text
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.clone()))
                .child(div().text_color(t.muted_foreground).child(note.message.clone())),
            None => text.child(note.message.clone()),
        };
        let shadow = crate::style::drop_shadow_color(t);
        let live = if leaving {
            accesskit::Live::Off
        } else {
            accesskit::Live::Polite
        };
        let card = treen_base::feedback::message(("toast", id), note.title.as_ref(), &note.message, live, window)
            .group(CARD_GROUP)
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
            .child(Icon::new(icon).with_size(Size::Medium))
            .child(text)
            .child(
                Button::new(("toast-close", id))
                    .ghost()
                    .xsmall()
                    .icon(IconName::X)
                    .absolute()
                    .top(t.space().s4)
                    .right(t.space().s4)
                    .when(!self.focused, |d| {
                        d.invisible().group_hover(CARD_GROUP, |s| s.visible())
                    })
                    .disabled(leaving)
                    .accessibility_label(crate::tr("common.close"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.dismiss(id, window, cx);
                    })),
            );
        let card = theme_shadow(card.shadow_lg(), shadow);
        let travel = if self.position.is_top() {
            -TRAVEL
        } else if self.position == NotificationPosition::Center {
            0.
        } else {
            TRAVEL
        };
        crate::animation::fade_slide(px(travel))(card, shown.0).into_any_element()
    }
}

impl Render for NotificationList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.list.is_empty() {
            return div().absolute();
        }
        let focused = self.focus.observe(window, cx);
        if focused != self.focused {
            self.focused = focused;
            self.interaction_changed(cx);
        }
        if self.list.is_empty() {
            return div().absolute();
        }
        let expanded = self.list.is_paused();
        let metrics = cx.theme().metrics();
        let gap = metrics.notification_gap;
        let margin = cx.theme().space().s16;
        let room = window.viewport_size().width;
        let columns = self.columns(window, cx);
        let available = (room - margin * 2. - gap * (columns - 1.)) / columns;
        let width = metrics.notification_width.min(available.max(Pixels::ZERO));
        // Let GPUI center even a multi-line message correctly on its first frame.
        let natural_height = self.position == NotificationPosition::Center && self.list.items().len() == 1;
        let mut height = px(0.);
        let motion = cx.theme().motion_tokens();
        let position = Transition::new(motion.duration_enter).with_easing(motion.easing_standard);
        let mut cards = Vec::with_capacity(self.list.items().len());
        let label = LabelMetrics::new(window, cx.theme());
        // Start at the anchored edge and paint in reverse so the newest card is on top.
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
            let offset = position.sample(("toast-offset", id), offset, window, cx);
            let side = position.sample(("toast-side", id), inset, window, cx);
            let card = div()
                .id(("toast-item", id))
                .when(!natural_height, |d| {
                    d.absolute().left(side).right(side).when_else(
                        self.position.is_top(),
                        |d| d.top(offset),
                        |d| d.bottom(offset),
                    )
                })
                .when(!visible, |d| d.invisible())
                .child(self.card(item, visible, label, window, cx));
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
            .w(width)
            .flex_none()
            .when(!natural_height, |d| d.h(height))
            .key_context(CONTEXT);
        let dismiss = cx.processor(|this, (), window, cx| {
            let Some(id) = this.list.latest_active().map(|item| item.id) else {
                return false;
            };
            this.dismiss(id, window, cx);
            true
        });
        let stack = self
            .focus
            .bind(stack, crate::tr("common.notifications"), move |window, cx| {
                dismiss((), window, cx)
            })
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
        // Keep the default stack responsive on resize. Explicit positions and
        // neighboring bottom stacks retain their own horizontal anchors.
        let anchor = if self.position == NotificationPosition::BottomRight
            && columns == 1.
            && crate::overlay::narrow_window(window)
            && self.list.items().all(|item| item.value.note.position.is_none())
        {
            NotificationPosition::BottomCenter
        } else {
            self.position
        };
        anchor.layer(stack, margin, window)
    }
}
