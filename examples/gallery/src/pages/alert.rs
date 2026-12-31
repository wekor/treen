use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Alert::info("notice", "Hello"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |p, _| treen::Alert::new(p.id, tr("saved")).into_any_element(),
        |_| r#"treen::Alert::new("saved", "更改已保存")"#,
    ),
    variant(
        "examples.info",
        |preview, _| treen::Alert::info(preview.id, tr("info")).into_any_element(),
        |_| r#"treen::Alert::info("update", "有新版本可用")"#,
    ),
    variant(
        "examples.success",
        |preview, _| treen::Alert::success(preview.id, tr("saved")).into_any_element(),
        |_| r#"treen::Alert::success("saved", "更改已保存")"#,
    ),
    variant(
        "examples.warning",
        |preview, _| treen::Alert::warning(preview.id, tr("warning")).into_any_element(),
        |_| r#"treen::Alert::warning("disk", "存储空间不足")"#,
    ),
    variant(
        "examples.error",
        |preview, _| treen::Alert::error(preview.id, tr("error")).into_any_element(),
        |_| r#"treen::Alert::error("error", "上传失败")"#,
    ),
    variant(
        "examples.with_title",
        |preview, _| {
            treen::Alert::new(preview.id, tr("report_detail"))
                .title(tr("report"))
                .into_any_element()
        },
        |_| r#"treen::Alert::new("report", "3 个批次待审核。").title("周报")"#,
    ),
    variant(
        "examples.with_action",
        |preview, _| {
            treen::Alert::error(preview.id, tr("error"))
                .action(treen::Button::copy("copy-error", tr("error")))
                .into_any_element()
        },
        |_| {
            r#"treen::Alert::error("error", "上传失败")
    .action(treen::Button::copy("copy-error", "上传失败"))"#
        },
    ),
    variant(
        "examples.update_notice",
        |preview, _| {
            treen::Alert::info(preview.id, tr("update_detail"))
                .title(tr("info"))
                .into_any_element()
        },
        |_| {
            r#"treen::Alert::info("update", "下载完成后，重新启动应用即可使用新版本。")
    .title("有新版本可用")"#
        },
    ),
];
