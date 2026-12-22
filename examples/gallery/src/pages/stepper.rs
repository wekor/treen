use treen::Sizable as _;
use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;

use super::{Preview, Variant, controls, variant};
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
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact;
    let i = preview.index;
    treen::Stepper::new(preview.id)
        .items(
            controls()
                .into_iter()
                .map(|(key, name)| treen::StepperItem::new().title(tr(key)).icon(name)),
        )
        .selected_index(preview.examples.steps[i])
        .when(i == 1 || compact, |s| s.small())
        .on_select(cx.listener(move |this, step: &usize, _, cx| {
            this.examples.steps[i] = *step;
            cx.notify();
        }))
        .into_any_element()
}
