use treen::Sizable as _;
use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;

use super::{Preview, Variant, controls, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Stepper::new("steps").item(treen::StepperItem::new().title("Setup"))
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::{IconName, Stepper, StepperItem};

Stepper::new("steps")
    .item(StepperItem::new().title("通用").icon(IconName::Settings))
    .item(StepperItem::new().title("权限").icon(IconName::Lock))
    .item(StepperItem::new().title("文件").icon(IconName::Folder))
    .selected_index(1)"#
    }),
    variant("examples.compact", render, |_| {
        r#"use treen::{IconName, Sizable, Stepper, StepperItem};

Stepper::new("steps")
    .item(StepperItem::new().title("通用").icon(IconName::Settings))
    .item(StepperItem::new().title("权限").icon(IconName::Lock))
    .item(StepperItem::new().title("文件").icon(IconName::Folder))
    .selected_index(2)
    .small()"#
    }),
    variant("examples.vertical_steps", render, |_| {
        r#"use treen::gpui::{Axis, ParentElement};
use treen::{Button, IconName, Notification, Sizable, Stepper, StepperItem, push_notification};

let selected = window.use_keyed_state("current-step", cx, |_, _| 1usize);
Stepper::new("steps")
    .axis(Axis::Vertical)
    .item(
        StepperItem::new()
            .title("通用")
            .icon(IconName::Settings)
            .description("名称、语言和外观。说明文字过长时会自动换行。"),
    )
    .item(
        StepperItem::new()
            .title("权限")
            .icon(IconName::Lock)
            .description("决定谁可以查看和编辑。")
            .child(
                Button::new("invite").label("邀请成员").small()
                    .on_click(|_, window, cx| {
                        push_notification(window, Notification::success("已点击按钮"), cx);
                    }),
            ),
    )
    .item(StepperItem::new().title("文件").icon(IconName::Folder))
    .small()
    .selected_index(*selected.read(cx))
    .on_select(move |index, _, cx| {
        selected.update(cx, |current, cx| {
            *current = *index;
            cx.notify();
        });
    })"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact;
    let i = preview.index;
    treen::Stepper::new(preview.id)
        .items(controls().into_iter().enumerate().map(|(step, (key, name))| {
            treen::StepperItem::new()
                .title(tr(key))
                .icon(name)
                .when(i == 2, |item| match step {
                    0 => item.description(tr("stepper.general_detail")),
                    1 => item.description(tr("stepper.access_detail")).child(
                        treen::Button::new("invite")
                            .label(tr("stepper.invite"))
                            .small()
                            .on_click(|_, w, cx| note(tr("clicked"), w, cx)),
                    ),
                    _ => item,
                })
        }))
        .when(i == 2, |s| s.axis(Axis::Vertical))
        .selected_index(preview.examples.steps[i])
        .when(i >= 1 || compact, |s| s.small())
        .on_select(cx.listener(move |this, step: &usize, _, cx| {
            this.examples.steps[i] = *step;
            cx.notify();
        }))
        .into_any_element()
}
