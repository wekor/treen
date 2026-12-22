//! Button variants and their colors in each interaction state.

use gpui::{App, Hsla};
use treen_theme::{ActiveTheme as _, StatusColor};

use super::Button;

/// Semantic button styles. Use `Button::colors` for a custom palette.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum ButtonVariant {
    /// Use the standard button surface.
    #[default]
    Default,
    /// Emphasize the primary action.
    Primary,
    /// Use a subdued surface for secondary actions.
    Secondary,
    /// Mark a destructive action.
    Destructive,
    /// Emphasize a positive action.
    Success,
    /// Highlight an action that needs attention.
    Warning,
    /// Show the surface only on interaction.
    Ghost,
    /// Align the action with surrounding text.
    Link,
}

/// Shortcuts for selecting a button variant.
pub trait ButtonVariants: Sized {
    /// Choose the semantic appearance of this button.
    fn with_variant(self, variant: ButtonVariant) -> Self;

    /// Emphasize the primary action.
    fn primary(self) -> Self {
        self.with_variant(ButtonVariant::Primary)
    }

    /// Use the secondary surface.
    fn secondary(self) -> Self {
        self.with_variant(ButtonVariant::Secondary)
    }

    /// Mark a destructive action.
    fn destructive(self) -> Self {
        self.with_variant(ButtonVariant::Destructive)
    }

    /// Apply the success colors.
    fn success(self) -> Self {
        self.with_variant(ButtonVariant::Success)
    }

    /// Apply the warning colors.
    fn warning(self) -> Self {
        self.with_variant(ButtonVariant::Warning)
    }

    /// Use a transparent resting state.
    fn ghost(self) -> Self {
        self.with_variant(ButtonVariant::Ghost)
    }

    /// Style the button as an inline link.
    fn link(self) -> Self {
        self.with_variant(ButtonVariant::Link)
    }
}

/// Custom foreground, border and background colors for a button.
#[derive(Clone, Copy)]
pub struct ButtonColors {
    /// Background at rest.
    pub bg: Hsla,
    /// Text and icon color.
    pub fg: Hsla,
    /// Background while hovered.
    pub hover: Hsla,
    /// Background while pressed.
    pub active: Hsla,
    /// Optional stroke around the button.
    pub border: Option<Hsla>,
}

/// Theme color for a text-only button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkColor {
    /// A foreground supplied by the caller.
    Custom(Hsla),
    /// The foreground for a destructive action.
    Destructive,
}

/// Keep semantic choices until render so existing buttons follow a theme change.
#[derive(Clone, Copy)]
pub(super) enum ColorSource {
    Variant,
    Solid,
    Link(LinkColor),
    Custom(ButtonColors),
}

impl Button {
    /// Override the variant's colors for all states.
    pub fn colors(mut self, colors: ButtonColors) -> Self {
        self.colors = ColorSource::Custom(colors);
        self
    }

    /// Use a neutral outline on a default button, or the current variant's tinted outline.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// Fill primary, success, warning and destructive buttons with their theme color.
    /// Other variants keep their usual appearance.
    pub fn filled(mut self, variant: ButtonVariant) -> Self {
        self.colors = ColorSource::Solid;
        self.with_variant(variant)
    }

    /// Resolve a link's foreground from the active theme at render time.
    pub fn link_color(mut self, color: LinkColor) -> Self {
        self.colors = ColorSource::Link(color);
        self.link()
    }
}

impl ColorSource {
    fn resolve(self, variant: ButtonVariant, cx: &App) -> Option<ButtonColors> {
        let t = cx.theme();
        match self {
            Self::Variant => None,
            Self::Custom(colors) => Some(colors),
            Self::Link(LinkColor::Custom(fg)) => Some(ButtonColors::text(fg)),
            Self::Link(LinkColor::Destructive) => Some(ButtonColors::text(t.status(StatusColor::Destructive).text)),
            Self::Solid => {
                let colors = t.status(match variant {
                    ButtonVariant::Success => StatusColor::Success,
                    ButtonVariant::Warning => StatusColor::Warning,
                    ButtonVariant::Destructive => StatusColor::Destructive,
                    _ => return None,
                });
                Some(ButtonColors {
                    bg: colors.fill,
                    fg: colors.foreground,
                    hover: colors.hover,
                    active: colors.active,
                    border: None,
                })
            }
        }
    }
}

impl ButtonColors {
    /// A link keeps a transparent background in all states.
    fn text(fg: Hsla) -> Self {
        let clear = gpui::transparent_black();
        Self {
            bg: clear,
            fg,
            hover: clear,
            active: clear,
            border: None,
        }
    }
}

impl ButtonVariants for Button {
    fn with_variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
}

/// A button's colors in one state.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) bg: Hsla,
    pub(super) border: Hsla,
    pub(super) fg: Hsla,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Rest,
    Hovered,
    Pressed,
    Selected,
}

impl State {
    fn color(self, rest: Hsla, hover: Hsla, active: Hsla) -> Hsla {
        match self {
            Self::Rest => rest,
            Self::Hovered => hover,
            Self::Pressed | Self::Selected => active,
        }
    }
}

/// Resolve a palette for one state without storing theme colors between frames.
fn look(variant: ButtonVariant, outline: bool, state: State, cx: &App) -> Look {
    let t = cx.theme();
    let clear = gpui::transparent_black();
    let filled = |bg, fg| Look { bg, fg, border: clear };
    // GPUI paints borders over the fill. Only explicit outlines should tint the edge again.
    let status = |role| {
        let colors = t.status(role);
        Look {
            bg: state.color(colors.soft, colors.soft_hover, colors.soft_hover),
            fg: colors.text,
            border: if outline { colors.fill.opacity(0.4) } else { clear },
        }
    };
    match variant {
        ButtonVariant::Default if outline => {
            let (rest, hover, border) = if t.is_dark() {
                (t.input.opacity(0.3), t.input.opacity(0.5), t.input)
            } else {
                (t.background, t.muted, t.border)
            };
            Look {
                bg: state.color(rest, hover, hover),
                border,
                fg: t.foreground,
            }
        }
        ButtonVariant::Primary if outline => Look {
            bg: state.color(t.primary.opacity(0.1), t.primary.opacity(0.2), t.primary.opacity(0.4)),
            border: t.primary,
            fg: t.primary,
        },
        ButtonVariant::Default | ButtonVariant::Primary => filled(
            state.color(t.primary, t.primary.opacity(0.8), t.primary.opacity(0.8)),
            t.primary_foreground,
        ),
        ButtonVariant::Secondary if outline => Look {
            bg: state.color(
                t.secondary.opacity(0.1),
                t.secondary.opacity(0.2),
                t.secondary.opacity(0.4),
            ),
            border: t.secondary.opacity(0.4),
            fg: t.secondary_foreground,
        },
        ButtonVariant::Secondary => filled(
            state.color(t.secondary, t.secondary_hover(), t.secondary_hover()),
            t.secondary_foreground,
        ),
        ButtonVariant::Destructive => status(StatusColor::Destructive),
        ButtonVariant::Success => status(StatusColor::Success),
        ButtonVariant::Warning => status(StatusColor::Warning),
        ButtonVariant::Ghost => {
            let hover = if t.is_dark() { t.muted.opacity(0.5) } else { t.muted };
            filled(state.color(clear, hover, hover), t.foreground)
        }
        ButtonVariant::Link => filled(clear, t.primary),
    }
}

pub(super) struct Palette {
    pub(super) rest: Look,
    pub(super) hovered: Look,
    pub(super) pressed: Look,
    pub(super) selected: Look,
}

impl Button {
    pub(super) fn palette(&self, cx: &App) -> Palette {
        let custom = self.colors.resolve(self.variant, cx);
        let resolve = |state| {
            let Some(colors) = custom else {
                return look(self.variant, self.outline, state, cx);
            };
            Look {
                bg: state.color(colors.bg, colors.hover, colors.active),
                border: colors.border.unwrap_or(colors.bg),
                fg: colors.fg,
            }
        };
        Palette {
            rest: resolve(State::Rest),
            hovered: resolve(State::Hovered),
            pressed: resolve(State::Pressed),
            selected: resolve(State::Selected),
        }
    }
}
