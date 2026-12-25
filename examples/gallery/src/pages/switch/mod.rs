pub mod example;

use treen::gpui::*;

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Switch::new("sync").label("Sync"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.on", render, |_| {
        r#"treen::Switch::new("sync").label("同步")
    .checked(true)"#
    }),
    variant("examples.off", render, |_| {
        r#"treen::Switch::new("sync").label("同步")
    .checked(false)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"treen::Switch::new("sync").label("同步")
    .checked(true).disabled(true)"#
    }),
    variant(
        "examples.small",
        render,
        |_| r#"treen::Switch::new("sync").small().label("同步").checked(true)"#,
    ),
    standalone(
        "examples.transition",
        |p, _| super::demo(&p.examples.transition_example, example::SyncSettings::new),
        |_| include_str!("example.rs"),
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let switch = treen::Switch::new(preview.id);
    let switch = if i == 3 { switch.small() } else { switch };
    switch
        .checked(preview.examples.switches[i])
        .disabled(i == 2)
        .label(tr("sync"))
        .on_change(cx.listener(move |this, on: &bool, _, cx| {
            this.examples.switches[i] = *on;
            cx.notify();
        }))
        .into_any_element()
}
