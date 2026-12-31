use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{IconName, SheetSide};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    render,
    |_| r#"treen::open_sheet(window, cx, |sheet, _, _| sheet.title("周报"));"#,
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::Button::new("open").outline().label("打开抽屉")
    .on_click(|_, window, cx| {
        treen::open_sheet(window, cx, |sheet, _, _| {
            sheet.title("周报").child("3 个批次待审核。")
        });
    })"#
    }),
    variant("examples.wide", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("周报").w(px(520.)).child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_left", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Left).title("周报").child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_top", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Top).title("周报").child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_bottom", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Bottom).title("周报").child("3 个批次待审核。")
});"#
    }),
    variant("examples.custom_padding", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("周报").p(px(32.)).child("3 个批次待审核。")
});"#
    }),
    variant("examples.file_details", file_sheet, |_| {
        r#"use treen::{Button, IconName, Typography, gpui::img, h_flex, open_sheet, prelude::*};

h_flex().gap_3()
    .child(img("dawn.png").w(px(80.)).rounded_md())
    .child(div().mr_4().child("dawn.png"))
    .child(Button::new("file").outline().icon(IconName::PanelRight)
        .label("文件信息").on_click(|_, w, cx| {
            open_sheet(w, cx, |sheet, _, _| {
                sheet.title("dawn.png")
                    .child(img("dawn.png").w_full().rounded_lg())
                    .child(Typography::muted("PNG · 480 × 270 · 57 KB"))
            });
        }))"#
    }),
];

fn file_sheet(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let action = preview
        .trigger("file_info")
        .outline()
        .icon(IconName::PanelRight)
        .on_click(|_, w, cx| {
            treen::open_sheet(w, cx, |sheet, _, _| {
                sheet
                    .title("dawn.png")
                    .child(img("dawn.png").w_full().rounded_lg())
                    .child(treen::Typography::muted("PNG · 480 × 270 · 57 KB"))
            });
        });
    treen::h_flex()
        .gap_3()
        .child(img("dawn.png").w(px(80.)).rounded_md())
        .child(div().mr_4().child("dawn.png"))
        .child(action)
        .into_any_element()
}

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let (side, icon) = match i {
        2 => (SheetSide::Left, IconName::PanelLeft),
        3 => (SheetSide::Top, IconName::PanelTop),
        4 => (SheetSide::Bottom, IconName::PanelBottom),
        _ => (SheetSide::Right, IconName::PanelRight),
    };
    preview
        .trigger(if i == 0 { "open_sheet" } else { "view_report" })
        .map(|b| if i == 0 { b.outline() } else { b.icon(icon) })
        .on_click(move |_, w, cx| {
            treen::open_sheet(w, cx, move |s, _, _| {
                s.side(side)
                    .title(tr("report"))
                    .when(i == 1, |sheet| sheet.w(px(520.)))
                    .when(i == 5, |sheet| sheet.p(px(32.)))
                    .child(tr("report_detail"))
            });
        })
        .into_any_element()
}
