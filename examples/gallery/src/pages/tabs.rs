use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::TabBar::new("tabs").child(treen::Tab::new().label("Home"))
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::{Tab, TabBar};

TabBar::new("tabs").selected_id("all")
    .child(Tab::new().id("all").label("全部"))
    .child(Tab::new().id("pending").label("待处理"))
    .child(Tab::new().id("done").label("已完成"))"#
    }),
    variant("examples.with_disabled_tab", render, |_| {
        r#"use treen::{Tab, TabBar};

TabBar::new("tabs").selected_index(1)
    .child(Tab::new().id("all").label("全部"))
    .child(Tab::new().id("pending").label("待处理"))
    .child(Tab::new().id("done").label("已完成").disabled(true))"#
    }),
    variant("examples.with_count", render, |_| {
        r#"use treen::{Tab, TabBar};

// Pass `None` while a count is still loading.
TabBar::new("tabs").selected_id("all")
    .child(Tab::new().id("all").label("全部").count(128))
    .child(Tab::new().id("pending").label("待处理").count(12))
    .child(Tab::new().id("done").label("已完成").count(None))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::TabBar::new(preview.id)
        .selected_index(preview.examples.tabs[i])
        .children(["all", "pending", "done"].into_iter().enumerate().map(|(n, k)| {
            let count = [Some(128), Some(12), None][n].filter(|_| i == 2);
            treen::Tab::new()
                .id(k)
                .label(tr(k))
                .count(count)
                .disabled(i == 1 && n == 2)
        }))
        .on_select(cx.listener(move |this, n: &usize, _, cx| {
            this.examples.tabs[i] = *n;
            cx.notify();
        }))
        .into_any_element()
}
