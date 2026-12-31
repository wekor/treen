use treen::gpui::*;
use treen::{Button, IconName, Notification, NotificationPosition, Sizable as _, push_notification};

use super::{Preview, Variant, inline, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"use treen::{Notification, push_notification};

push_notification(window, Notification::info("有新版本可用"), cx);"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.info", render, |_| {
        r#"use treen::{Button, Notification, push_notification};

Button::new("notice").outline().label("显示通知")
    .on_click(|_, window, cx| {
        push_notification(window, Notification::info("有新版本可用"), cx);
    })"#
    }),
    variant("examples.success", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::success("更改已保存"),
    cx,
);"#
    }),
    variant("examples.warning", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::warning("存储空间不足"),
    cx,
);"#
    }),
    variant("examples.error", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::error("上传失败"),
    cx,
);"#
    }),
    variant("examples.positions", positions, |e| POSITIONS[e.toast_position].2),
    variant("examples.above_sheet", above_sheet, |_| {
        r#"use treen::{Button, Notification, gpui::ParentElement, open_sheet, push_notification};

open_sheet(window, cx, |sheet, _, _| {
    sheet.title("详情").child(
        Button::new("save").label("保存").on_click(|_, window, cx| {
            push_notification(window, Notification::success("更改已保存"), cx);
        }),
    )
});"#
    }),
];

macro_rules! position {
    ($label:literal, $position:ident) => {
        (
            $label,
            NotificationPosition::$position,
            concat!(
                "use treen::{Notification, NotificationPosition, push_notification};\n\n",
                "push_notification(\n    window,\n    Notification::info(\"有新版本可用\").position(NotificationPosition::",
                stringify!($position),
                "),\n    cx,\n);",
            ),
        )
    };
}

const POSITIONS: &[(&str, NotificationPosition, &str)] = &[
    position!("toast.top_left", TopLeft),
    position!("toast.top_center", TopCenter),
    position!("toast.top_right", TopRight),
    position!("toast.center", Center),
    position!("toast.bottom_left", BottomLeft),
    position!("toast.bottom_center", BottomCenter),
    position!("toast.bottom_right", BottomRight),
];

fn positions(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    inline(cx)
        .flex_col()
        .children([0..3, 3..4, 4..7].map(|row| {
            inline(cx).children(row.map(|i| {
                let (key, position, _) = POSITIONS[i];
                Button::new(key)
                    .small()
                    .outline()
                    .w(px(120.))
                    .label(tr(key))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.examples.toast_position = i;
                        cx.notify();
                        push_notification(window, Notification::info(tr("info")).position(position), cx);
                    }))
            }))
        }))
        .into_any_element()
}

fn above_sheet(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    preview
        .trigger("open")
        .icon(IconName::PanelRight)
        .on_click(|_, window, cx| {
            treen::open_sheet(window, cx, |sheet, _, _| {
                sheet
                    .title(tr("details"))
                    .child(Button::new("save").label(tr("save")).on_click(|_, window, cx| {
                        push_notification(window, Notification::success(tr("saved")), cx);
                    }))
            });
        })
        .into_any_element()
}

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let button = if i == 0 {
        preview.trigger("show_notification").outline()
    } else {
        preview.trigger(VARIANTS[i].title).icon(IconName::Bell)
    };
    button
        .on_click(move |_, w, cx| {
            push_notification(
                w,
                match i {
                    0 => Notification::info(tr("info")),
                    1 => Notification::success(tr("saved")),
                    2 => Notification::warning(tr("warning")),
                    _ => Notification::error(tr("error")),
                },
                cx,
            )
        })
        .into_any_element()
}
