//! Input frames and picker triggers share their border, text size and focus color.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::ControlState;
use treen_theme::ActiveTheme as _;

use crate::Size;
use crate::style::BORDER_WIDTH;

/// A field's own background stays transparent so it can sit on either a card or a dialog.
pub(crate) fn field_frame(size: Size, focused: bool, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .w_full()
        .rounded(size.control_radius(t))
        .border(BORDER_WIDTH)
        .border_color(if focused { t.ring } else { t.input })
        .text_size(size.control_text_size(t))
        .text_color(t.foreground)
}

/// Editors and pickers give validation precedence over the focus border.
pub(crate) fn apply_state(frame: Stateful<Div>, state: ControlState, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    frame
        .when(state.invalid, |d| d.border_color(theme.destructive))
        .when(state.disabled, |d| {
            d.opacity(theme.tokens().disabled_opacity).cursor_not_allowed()
        })
}

pub(crate) fn picker_with_state(
    id: impl Into<ElementId>,
    size: Size,
    focused: bool,
    state: ControlState,
    cx: &App,
) -> Stateful<Div> {
    let trigger = picker_trigger(id, size, focused && !state.disabled, cx);
    apply_state(trigger, state, cx).when(!state.disabled && !state.read_only, |d| d.cursor_pointer())
}

/// A field that opens a picker, with a value on the left and an icon on the right.
pub fn picker_trigger(id: impl Into<ElementId>, size: Size, focused: bool, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    field_frame(size, focused, cx)
        .id(id)
        .flex()
        .items_center()
        .gap(size.control_gap(theme))
        .h(size.control_height(theme))
        .pl(size.control_padding(theme))
        .pr(size.icon_padding(theme))
}

#[cfg(test)]
mod tests {
    use super::picker_with_state;
    use crate::{ActiveTheme as _, Size, tests::themed_app};
    use gpui::Styled as _;
    use treen_base::ControlState;

    #[test]
    fn a_disabled_picker_reads_the_theme_and_keeps_the_validation_border() {
        let app = themed_app();
        app.update(|cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.disabled_opacity = 0.7;
            config.resolve().unwrap().install(cx);
            let disabled = ControlState {
                disabled: true,
                invalid: true,
                ..Default::default()
            };
            let mut picker = picker_with_state("picker", Size::Medium, true, disabled, cx);
            assert_eq!(picker.style().opacity, Some(0.7));
            assert_eq!(picker.style().border_color, Some(cx.theme().destructive));
            let mut enabled = picker_with_state("picker", Size::Medium, true, ControlState::default(), cx);
            assert_eq!(enabled.style().opacity, None);
            assert_eq!(enabled.style().border_color, Some(cx.theme().ring));
        });
    }
}
