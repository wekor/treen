//! Input frames and picker triggers share their border, text size and focus color.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::ControlState;
use treen_theme::ActiveTheme as _;

use crate::Size;

pub(crate) fn field_frame(size: Size, state: ControlState, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .relative()
        .w_full()
        .rounded(size.control_radius(t))
        .border_1()
        .text_size(size.control_text_size(t))
        .text_color(t.foreground)
        .when(t.is_dark(), |d| d.bg(t.input.opacity(0.3)))
        .when(state.disabled, |d| {
            d.opacity(t.tokens().disabled_opacity).cursor_not_allowed()
        })
}

/// Resolve the outline after the caller's border, radius and shadow overrides.
pub(crate) fn field_outline(mut frame: Stateful<Div>, focused: bool, state: ControlState, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let (edge, ring) = if state.invalid {
        let color = t.destructive;
        let edge = if t.is_dark() { color.opacity(0.5) } else { color };
        let halo = color.opacity(if t.is_dark() { 0.4 } else { 0.2 });
        (edge, Some((halo, t.metrics().invalid_halo_width)))
    } else if focused && !state.disabled {
        (t.ring, Some((t.ring.opacity(0.5), t.metrics().focus_halo_width)))
    } else {
        (t.input, None)
    };
    let style = frame.style();
    style.border_color.get_or_insert(edge);
    let Some((color, width)) = ring.filter(|_| style.box_shadow.is_none()) else {
        return frame;
    };

    // A drop shadow would also show through the field's translucent fill.
    let border = Edges::<AbsoluteLength>::from(style.border_widths.clone());
    let corners = Corners::<AbsoluteLength>::from(style.corner_radii.clone());
    frame.child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let rem = window.rem_size();
                let bounds = bounds.extend(border.to_pixels(rem));
                let radii = corners.to_pixels(rem).clamp_radii_for_quad_size(bounds.size);
                window.paint_quad(
                    gpui::outline(bounds.dilate(width), color, BorderStyle::Solid)
                        .border_widths(width)
                        .corner_radii(radii.map(|r| *r + width)),
                );
            },
        )
        .absolute()
        .inset_0(),
    )
}

fn picker_frame(id: impl Into<ElementId>, size: Size, focused: bool, state: ControlState, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    field_outline(field_frame(size, state, cx).id(id), focused, state, cx)
        .flex()
        .items_center()
        .gap(size.control_gap(theme))
        .h(size.control_height(theme))
        .pl(size.control_padding(theme))
        .pr(size.icon_padding(theme))
}

pub(crate) fn picker_with_state(
    id: impl Into<ElementId>,
    size: Size,
    focused: bool,
    state: ControlState,
    cx: &App,
) -> Stateful<Div> {
    picker_frame(id, size, focused, state, cx).when(!state.disabled && !state.read_only, |d| d.cursor_pointer())
}

/// A field that opens a picker, with a value on the left and an icon on the right.
pub fn picker_trigger(id: impl Into<ElementId>, size: Size, focused: bool, cx: &App) -> Stateful<Div> {
    picker_frame(id, size, focused, ControlState::default(), cx)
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
