mod scale;

use treen::{ScrollableElement as _, Typography, h_flex, prelude::*, v_flex};

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| {
        Typography::code("cargo run -- Typography")
            .selectable(true)
            .into_any_element()
    },
    |_| {
        r#"let code = "cargo run -- Typography";
treen::Typography::code(code).selectable(true)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default_headings",
        |preview, cx| {
            if preview.compact {
                return v_flex()
                    .gap(cx.theme().space().s8)
                    .child(Typography::h2(tr("typography.workspace")))
                    .child(Typography::h4(tr("team_members")))
                    .into_any_element();
            }
            v_flex()
                .gap(cx.theme().space().s16)
                .child(Typography::h1(text!(tr("typography.workspace"))))
                .child(Typography::h2(text!(tr("team_members"))))
                .child(Typography::h3(text!(tr("typography.invite"))))
                .child(Typography::h4(text!(tr("typography.permissions"))))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Typography, prelude::*, v_flex};

v_flex().gap(cx.theme().space().s16)
    .child(Typography::h1(text!("工作区设置")))
    .child(Typography::h2(text!("团队成员")))
    .child(Typography::h3(text!("邀请新成员")))
    .child(Typography::h4(text!("访问权限")))"#
        },
    ),
    variant(
        "examples.body",
        |_, cx| {
            v_flex()
                .gap(cx.theme().space().s8)
                .child(Typography::body(text!(tr("typography.body"))))
                .child(Typography::muted(text!(tr("typography.hint"))))
                .child(Typography::small(text!(tr("typography.expiry"))))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Typography, prelude::*, v_flex};

v_flex().gap(cx.theme().space().s8)
    .child(Typography::body(text!("邀请已发送至 alex@example.com。")))
    .child(Typography::muted(text!("对方接受邀请后，就可以访问这个工作区。")))
    .child(Typography::small(text!("邀请链接 7 天后失效。")))"#
        },
    ),
    variant(
        "examples.inline_code",
        |_, cx| {
            h_flex()
                .flex_wrap()
                .gap(cx.theme().space().s4)
                .child(text!(tr("typography.run")))
                .child(Typography::code("cargo test --workspace").selectable(true))
                .child(text!(tr("typography.all_tests")))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Typography, h_flex, prelude::*};

let code = "cargo test --workspace";
h_flex().flex_wrap().gap(cx.theme().space().s4)
    .child(text!("运行"))
    .child(Typography::code(code).selectable(true))
    .child(text!("测试工作区内的所有包。"))"#
        },
    ),
    variant(
        "examples.selectable_text",
        |_, cx| {
            v_flex()
                .items_start()
                .gap(cx.theme().space().s8)
                .child(Typography::body(tr("typography.build")).selectable(true))
                .child(Typography::code("cargo build --release").selectable(true))
                .child(Typography::body(tr("typography.output")).selectable(true))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Typography, prelude::*, v_flex};

v_flex().items_start().gap(cx.theme().space().s8)
    .child(Typography::body("在项目根目录运行以下命令。").selectable(true))
    .child(Typography::code("cargo build --release").selectable(true))
    .child(Typography::body("编译完成后，可执行文件会保存在 target/release 目录。").selectable(true))"#
        },
    ),
    variant(
        "examples.drag_to_scroll",
        |_, _| {
            div()
                .h(px(120.))
                .child(
                    Typography::body(tr("typography.walk"))
                        .line_height(px(24.))
                        .selectable(true),
                )
                .overflow_y_scrollbar()
                .into_any_element()
        },
        |_| {
            r#"use treen::{ScrollableElement as _, Typography, prelude::*};

let route = "16:00  在老码头集合
16:15  沿河走到旧船厂
16:30  穿过周末市集
16:45  到桥下的咖啡店歇脚
17:10  走上石桥
17:20  拐进书店旁的小巷
17:40  在钟楼下等渡轮
18:00  坐船去对岸看日落";

div().h(px(120.))
    .child(Typography::body(route).line_height(px(24.)).selectable(true))
    .overflow_y_scrollbar()"#
        },
    ),
    variant(
        "examples.type_scale",
        |_, cx| scale::type_scale(cx).into_any_element(),
        |_| include_str!("typography/scale.rs"),
    ),
];
