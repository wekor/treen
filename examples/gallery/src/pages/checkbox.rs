use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Checkbox::new("terms").label("Terms"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步")"#,
    ),
    variant(
        "examples.checked",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").checked(true)"#,
    ),
    variant(
        "examples.indeterminate",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").indeterminate(true)"#,
    ),
    variant(
        "examples.disabled",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").disabled(true)"#,
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Checkbox::new(preview.id)
        .label(tr("sync"))
        .checked(preview.examples.checks[i] == Some(true))
        .indeterminate(preview.examples.checks[i].is_none())
        .disabled(i == 3)
        .on_change(cx.listener(move |this, on: &bool, _, cx| {
            this.examples.checks[i] = Some(*on);
            cx.notify();
        }))
        .into_any_element()
}
