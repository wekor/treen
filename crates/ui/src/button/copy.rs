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

/// The keyed state owns the timer, so removing the button cancels its feedback.
#[derive(Default)]
struct Confirmation {
    reset: Option<Task<()>>,
}

impl Confirmation {
    fn copy(&mut self, value: &str, cx: &mut Context<Self>) {
        if self.reset.is_some() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_owned()));
        self.reset = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            _ = this.update(cx, |state, cx| {
                state.reset = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state((self.id.clone(), "copied"), cx, |_, _| Confirmation::default());
        let done = state.read(cx).reset.is_some();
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
            .when(!done, |b| {
                b.on_click(move |_, _, cx| state.update(cx, |state, cx| state.copy(&value, cx)))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Confirmation;
    use crate::tests::themed_app;
    use gpui::AppContext as _;

    #[test]
    fn the_timer_does_not_retain_a_discarded_confirmation() {
        let app = themed_app();
        let state = app.update(|cx| cx.new(|_| Confirmation::default()));
        let weak = state.downgrade();
        app.update(|cx| state.update(cx, |state, cx| state.copy("one", cx)));
        app.run_until_parked();
        drop(state);
        app.run_until_parked();
        assert!(weak.upgrade().is_none());
    }
}
