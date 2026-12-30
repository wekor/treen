use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{Sizable as _, Stepper, Tab, TabBar};

use super::{Preview, Variant, controls, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Stepper::new("steps").item(treen::StepperItem::new().title("Setup"))
);

struct Sample {
    label: &'static str,
    apply: fn(Stepper) -> Stepper,
    code: &'static str,
}

// Use the same size expression for the preview and its copyable example.
macro_rules! sample {
    ($label:literal, $size:expr) => {
        Sample {
            label: $label,
            apply: |steps| steps.with_size($size),
            code: concat!(
                "use treen::{IconName, Sizable, Stepper, StepperItem};\n\n",
                "Stepper::new(\"steps\")\n    .with_size(",
                stringify!($size),
                ")\n",
                "    .item(StepperItem::new().title(\"通用\").icon(IconName::Settings))\n",
                "    .item(StepperItem::new().title(\"权限\").icon(IconName::Lock))\n",
                "    .item(StepperItem::new().title(\"文件\").icon(IconName::Folder))\n",
                "    .selected_index(1)"
            ),
        }
    };
}

const SIZES: &[Sample] = &[
    sample!("XS", treen::Size::XSmall),
    sample!("S", treen::Size::Small),
    sample!("M", treen::Size::Medium),
    sample!("L", treen::Size::Large),
    sample!("36 px", treen::gpui::px(36.)),
];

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
    variant("examples.sizes", sizes, |e| SIZES[e.step_size].code),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact || preview.index != 0;
    steps(preview, cx).when(compact, |s| s.small()).into_any_element()
}

fn sizes(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let selected = preview.examples.step_size;
    let tabs = TabBar::new("step-size")
        .small()
        .w(px(280.))
        .selected_index(selected)
        .children(SIZES.iter().map(|sample| Tab::new().label(sample.label)))
        .on_select(cx.listener(|this, &index, _, cx| {
            this.examples.step_size = index;
            cx.notify();
        }));
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .child(tabs)
        .child(
            div()
                .w_full()
                .flex_1()
                .flex()
                .items_center()
                .child((SIZES[selected].apply)(steps(preview, cx))),
        )
        .into_any_element()
}

fn steps(preview: Preview, cx: &mut Context<Gallery>) -> Stepper {
    let i = preview.index;
    Stepper::new(preview.id)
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
        .on_select(cx.listener(move |this, step: &usize, _, cx| {
            this.examples.steps[i] = *step;
            cx.notify();
        }))
}
