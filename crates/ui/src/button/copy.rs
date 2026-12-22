//! An icon button with local, short-lived confirmation after copying.

use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use super::{Button, ButtonVariants as _};
use crate::{IconName, Sizable as _};

impl Button {
    /// Copy the supplied text and show a check mark for two seconds.
    #[must_use]
    pub fn copy(id: impl Into<ElementId>, value: impl Into<SharedString>) -> impl IntoElement {
        CopyButton {
            id: id.into(),
            value: value.into(),
        }
    }
}

#[derive(IntoElement)]
struct CopyButton {
    id: ElementId,
    value: SharedString,
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state((self.id.clone(), "copied"), cx, |_, _| false);
        let done = *copied.read(cx);
        let value = self.value;
        Button::new(self.id)
            .ghost()
            .xsmall()
            .icon(if done { IconName::Check } else { IconName::Copy })
            .tooltip(crate::tr(if done { "common.copied" } else { "common.copy" }))
            .when(done, |button| {
                button.a11y_synthetic_children(|tree| {
                    tree.parent_node().set_live(accesskit::Live::Polite);
                })
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!done, |b| {
                b.on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    if *copied.read(cx) {
                        return;
                    }
                    cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
                    copied.update(cx, |c, cx| {
                        *c = true;
                        cx.notify();
                    });
                    let copied = copied.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(Duration::from_secs(2)).await;
                        copied.update(cx, |c, cx| {
                            *c = false;
                            cx.notify();
                        });
                    })
                    .detach();
                })
            })
    }
}
