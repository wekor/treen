use gpui::{AbsoluteLength, Pixels, Rems, Window, px};
use treen_theme::{ControlSize, Theme};

pub(crate) const LABEL_MARK_SIZE: Pixels = px(16.);
pub(crate) const BADGE_HEIGHT: Pixels = px(20.);
pub(crate) const BORDER_WIDTH: Pixels = px(1.);
pub(crate) const COMPACT_MENU_HEIGHT: Pixels = px(240.);

/// Keep the text and the first-line indicator aligned under local rem overrides.
#[derive(Clone, Copy)]
pub(crate) struct LabelMetrics {
    pub(crate) text_size: Rems,
    pub(crate) height: Pixels,
}

impl LabelMetrics {
    pub(crate) fn new(window: &Window, theme: &Theme) -> Self {
        let text_size = theme.font().body_size();
        let height = (text_size.to_pixels(window.rem_size()) * theme.typography().leading_snug)
            .ceil()
            .max(LABEL_MARK_SIZE);
        Self { text_size, height }
    }

    pub(crate) fn mark_margin(self, height: Pixels) -> Pixels {
        (self.height - height).max(px(0.)) * 0.5
    }
}

pub(crate) fn badge_height(window: &Window, theme: &Theme) -> Pixels {
    let type_scale = theme.typography();
    let size = type_scale.small.text_size().to_pixels(window.rem_size());
    BADGE_HEIGHT.max((size * type_scale.leading_snug).ceil() + BORDER_WIDTH * 2.)
}

/// A size step for controls or icons, or an explicit pixel size.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[allow(
    clippy::enum_variant_names,
    reason = "preserve the public Size::Size(Pixels) constructor"
)]
pub enum Size {
    /// Use an explicit pixel dimension.
    Size(Pixels),
    /// Use the smallest preset.
    XSmall,
    /// Use the small preset.
    Small,
    /// Use the default preset.
    #[default]
    Medium,
    /// Use the large preset.
    Large,
}

impl Size {
    pub(crate) fn control(self, theme: &Theme) -> ControlSize {
        let scale = theme.controls();
        match self {
            Self::XSmall => scale.xs,
            Self::Small => scale.sm,
            Self::Medium => scale.md,
            Self::Large => scale.lg,
            Self::Size(height) => ControlSize { height, ..scale.md },
        }
    }

    /// Single-line controls and their loading placeholders use the same height.
    pub fn control_height(self, theme: &Theme) -> Pixels {
        self.control(theme).height
    }

    /// Use the selected theme's text size for this control.
    pub fn control_text_size(self, theme: &Theme) -> Rems {
        self.control(theme).text_size()
    }

    pub(crate) fn control_icon(self) -> Self {
        match self {
            Self::XSmall | Self::Small => self,
            _ => Self::Medium,
        }
    }

    pub(crate) fn icon_length(self, theme: &Theme) -> AbsoluteLength {
        match self {
            Self::Size(px) => px.into(),
            Self::XSmall => theme.icon().i12.into(),
            Self::Small => theme.icon().i14.into(),
            Self::Medium => theme.icon().i16.into(),
            Self::Large => theme.icon().i24.into(),
        }
    }

    pub(crate) fn control_padding(self, theme: &Theme) -> Pixels {
        if self == Self::XSmall {
            theme.space().s8
        } else {
            theme.space().s10
        }
    }

    pub(crate) fn icon_padding(self, theme: &Theme) -> Pixels {
        match self {
            Self::XSmall | Self::Small => theme.space().s6,
            _ => theme.space().s8,
        }
    }

    pub(crate) fn control_gap(self, theme: &Theme) -> Pixels {
        match self {
            Self::XSmall | Self::Small => theme.space().s4,
            _ => theme.space().s6,
        }
    }

    pub(crate) fn control_radius(self, theme: &Theme) -> Pixels {
        match self {
            Self::XSmall | Self::Small => theme.radius().r8,
            _ => theme.radius().r10,
        }
    }
}

impl From<Pixels> for Size {
    fn from(px: Pixels) -> Self {
        Size::Size(px)
    }
}

/// Set a control's size using a named step or an explicit pixel value.
pub trait Sizable: Sized {
    /// Choose a preset or pass a pixel dimension.
    fn with_size(self, size: impl Into<Size>) -> Self;

    /// Apply the extra-small preset.
    fn xsmall(self) -> Self {
        self.with_size(Size::XSmall)
    }

    /// Apply the small preset.
    fn small(self) -> Self {
        self.with_size(Size::Small)
    }

    /// Apply the large preset.
    fn large(self) -> Self {
        self.with_size(Size::Large)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Badge, Checkbox, Kbd, Radio, Switch, tests::themed_app};
    use gpui::{Context, IntoElement, Keystroke, ParentElement, Render, Styled, Window, div, px};
    use std::{cell::Cell, rc::Rc};
    use treen_theme::ThemeConfig;

    #[test]
    fn compact_text_and_marks_follow_the_window_and_theme() {
        struct Samples(Rc<Cell<[f32; 7]>>);
        impl Render for Samples {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let heights = self.0.clone();
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(Checkbox::new("toggle").label("Toggle"))
                    .child(Radio::new("radio").label("Choice"))
                    .child(Switch::new("sync").label("Sync"))
                    .child(Switch::new("track"))
                    .child(Switch::new("compact").small())
                    .child(Badge::primary().label("New"))
                    .child(Kbd::new(Keystroke::parse("a").unwrap()))
                    .on_children_prepainted(move |bounds, _, _| {
                        assert_eq!(bounds.len(), 7);
                        heights.set(std::array::from_fn(|i| f32::from(bounds[i].size.height)));
                    })
            }
        }
        let heights = Rc::new(Cell::new([0.; 7]));
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Samples(heights.clone()));
        for (rem, label, badge) in [(16., 20., 20.), (32., 39., 35.)] {
            cx.update(|w, cx| {
                w.set_rem_size(px(rem));
                w.refresh();
                w.draw(cx).clear(cx);
            });
            let [check, radio, switch, track, small, tag, key] = heights.get();
            assert_eq!(
                [check, radio, switch, small, tag, key],
                [label, label, label, 14., badge, badge]
            );
            assert!((track - 18.4).abs() <= 0.5);
        }
        cx.update(|w, cx| {
            ThemeConfig::from_json(
                r#"{"tokens":{"font":{"body_size":16},"typography":{"leading_snug":1.5,"small":{"font_size":14}}}}"#,
            )
            .unwrap()
            .resolve()
            .unwrap()
            .install(cx);
            w.set_rem_size(px(16.));
            w.refresh();
            w.draw(cx).clear(cx);
        });
        let [check, radio, switch, _, small, tag, key] = heights.get();
        assert_eq!([check, radio, switch, small, tag, key], [24., 24., 24., 14., 23., 23.]);
    }
}
