use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"treen::Popover::new("more")
    .trigger(Button::new("details").label("详情"))
    .content(|_, _, _| div().child("3 个批次待审核。"))"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::Popover::new("more")
    .trigger(Button::new("details").label("详情"))
    .content(|_, _, _| {
        div().p_3().flex().flex_col().gap_2()
            .child("3 个批次待审核。")
    })"#
    }),
    variant("examples.with_action", render, |_| {
        r#"treen::Popover::new("more")
    .trigger(Button::new("details").label("详情"))
    .content(|_, _, _| {
        div().p_3().flex().flex_col().gap_2()
            .child("3 个批次待审核。")
            .child(Button::new("review").label("审核"))
    })"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Popover::new(preview.id)
        .trigger(preview.trigger("details"))
        .content(move |_, _, cx| {
            div()
                .flex()
                .flex_col()
                .p(cx.theme().space().md)
                .gap(cx.theme().space().sm)
                .child(tr("report_detail"))
                .when(i == 1, |d| {
                    d.child(
                        treen::Button::new("review")
                            .label(tr("review"))
                            .on_click(|_, w, cx| note(tr("review"), w, cx)),
                    )
                })
        })
        .into_any_element()
}
