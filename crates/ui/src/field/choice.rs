//! Labels, focus and indicator styles shared by choice controls.

use crate::ActiveTheme as _;
use crate::style::{LabelMetrics, control_shadow};
use gpui::*;
use treen_base::{ControlState, Pressable};

pub(crate) fn focus_visible(control: &mut Pressable, window: &mut Window, cx: &mut App) -> bool {
    let focus = control.focus_handle(window, cx);
    super::register_focus(focus);
    crate::focus_visible(focus, window)
}

pub(crate) fn row(
    control: Pressable,
    mark: impl IntoElement,
    label: Option<SharedString>,
    metrics: LabelMetrics,
    cx: &App,
) -> Pressable {
    control
        .flex()
        .items_start()
        .gap(cx.theme().space().sm)
        .text_size(metrics.text_size)
        .line_height(metrics.height)
        .text_color(cx.theme().foreground)
        .child(mark)
        .children(label.map(|text| div().min_w_0().child(text)))
}

pub(crate) struct MarkStyle {
    pub border: Hsla,
    pub background: Hsla,
    pub shadow: Vec<BoxShadow>,
}

pub(crate) fn mark_style(filled: bool, ringed: bool, state: ControlState, cx: &App) -> MarkStyle {
    let t = cx.theme();
    let border = if state.invalid {
        t.destructive
    } else if filled {
        t.primary
    } else if ringed {
        t.ring
    } else {
        t.input
    };
    MarkStyle {
        border,
        background: if filled { t.primary } else { t.background },
        shadow: control_shadow(ringed, cx),
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlState, mark_style};
    use crate::ActiveTheme as _;
    use crate::{halo, soft_shadow, tests::themed_app};

    #[test]
    fn validation_overrides_selection_without_hiding_keyboard_focus() {
        let app = themed_app();
        app.update(|cx| {
            let t = cx.theme();
            for (filled, ringed, border) in [
                (false, false, t.input),
                (false, true, t.ring),
                (true, false, t.primary),
                (true, true, t.primary),
            ] {
                let mut shadows = soft_shadow(cx);
                if ringed {
                    shadows.extend(halo(cx));
                }
                for invalid in [false, true] {
                    let state = ControlState {
                        invalid,
                        ..Default::default()
                    };
                    let mark = mark_style(filled, ringed, state, cx);
                    assert_eq!(mark.border, if invalid { t.destructive } else { border });
                    assert_eq!(mark.background, if filled { t.primary } else { t.background });
                    assert_eq!(mark.shadow, shadows);
                }
            }
        });
    }
}
