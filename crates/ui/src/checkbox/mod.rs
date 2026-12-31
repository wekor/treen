//! Controlled checkbox with keyboard focus and caller-owned state.

use std::{rc::Rc, time::Duration};

use crate::animation::toggle_phase;
use crate::field::choice;
use crate::style::{LABEL_MARK_SIZE, LabelMetrics};
use crate::{ActiveTheme as _, IconName, icon::paint_glyph};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

use treen_base::OnToggle;

/// A checkbox with an optional label and trailing content.
#[derive(IntoElement)]
#[must_use]
pub struct Checkbox {
    id: ElementId,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    tooltip_delay: Option<Duration>,
    name: Option<SharedString>,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    on_change: Option<OnToggle>,
    children: Vec<AnyElement>,
    style: Option<Box<StyleRefinement>>,
}

impl Checkbox {
    /// Create an unchecked checkbox with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            tooltip: None,
            tooltip_delay: None,
            name: None,
            checked: false,
            indeterminate: false,
            disabled: false,
            on_change: None,
            children: Vec::new(),
            style: None,
        }
    }

    /// Display a label beside the mark.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a hint when the pointer hovers or the control receives keyboard focus.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Override the initial pointer delay for this checkbox.
    pub fn tooltip_show_delay(mut self, delay: Duration) -> Self {
        self.tooltip_delay = Some(delay);
        self
    }

    /// Use this when the label is drawn outside the checkbox.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// Supply the current checked state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Show a dash for a partial selection. Activating a mixed checkbox requests a checked value.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Prevent changes and show the disabled appearance.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Propose a new checked state on activation, including true for a mixed state.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

/// Additional content follows the label inside the same hit target.
impl ParentElement for Checkbox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let filled = self.indeterminate || self.checked;
        let mut control = treen_base::checkbox(self.id.clone(), self.checked, self.indeterminate, self.on_change);
        control = control.when_some(self.tooltip.clone(), |c, text| {
            let c = c.when_some(self.tooltip_delay, crate::Pressable::tooltip_show_delay);
            crate::tooltip::attach(c, text, window, cx)
        });
        let options = crate::field::control_state(false, self.disabled, false);
        let ringed = !self.disabled && choice::focus_visible(&mut control, window, cx);
        // Keep the previous glyph during fade-out without creating an observed entity.
        let mark = window.with_global_id(self.id.clone(), |id, window| {
            window.with_element_state(id, |previous: Option<IconName>, _| {
                let mark = match (self.indeterminate, self.checked) {
                    (true, _) => IconName::Minus,
                    (_, true) => IconName::Check,
                    _ => previous.unwrap_or(IconName::Check),
                };
                (mark, mark)
            })
        });
        let duration = cx.theme().motion_tokens().duration_control;
        let opacity = toggle_phase((self.id, "mark-fade"), filled, duration, window, cx).0;
        let style = choice::mark_style(filled, ringed, options, cx);
        if window.is_a11y_active() {
            let name = self
                .name
                .or_else(|| self.label.clone())
                .or_else(crate::field::control_name)
                .or_else(|| self.tooltip.clone());
            control = crate::field::feedback(control, options).when_some(name, |c, l| c.accessibility_label(l));
        }
        let metrics = LabelMetrics::new(window, cx.theme());
        let indicator = check_mark(metrics, style, mark, opacity, cx);
        let mut root = choice::row(control.disabled(self.disabled), indicator, self.label, metrics, cx)
            .when(!self.disabled, |c| c.cursor_pointer())
            .when(self.disabled, |c| {
                c.opacity(cx.theme().tokens().disabled_opacity).cursor_not_allowed()
            });
        if let Some(style) = self.style {
            root.style().refine(&style);
        }
        RenderOnce::render(root.children(self.children), window, cx)
    }
}

pub(crate) fn check_mark(
    metrics: LabelMetrics,
    style: choice::MarkStyle,
    mark: IconName,
    opacity: f32,
    cx: &App,
) -> impl IntoElement + use<> {
    let on_primary = cx.theme().primary_foreground;
    let corners = cx.theme().radius().r6.min(LABEL_MARK_SIZE * 0.25).into();
    crate::style::graphic::square(
        LABEL_MARK_SIZE.into(),
        metrics.mark_margin(LABEL_MARK_SIZE),
        move |bounds, window, cx| {
            window.paint_drop_shadows(bounds, corners, &style.shadow);
            window.paint_quad(quad(
                bounds,
                corners,
                style.background,
                px(1.),
                style.border,
                BorderStyle::default(),
            ));
            if opacity > 0. {
                paint_glyph(mark, bounds.inset(px(1.)), on_primary.opacity(opacity), window, cx);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::Checkbox;
    use crate::tests::{accessibility_nodes, press, themed_app};
    use gpui::{Context, IntoElement, Modifiers, ParentElement, Render, Styled, Window, div, point, px, size};

    struct Choice(Option<bool>);

    impl Render for Choice {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .items_start()
                .child(
                    Checkbox::new("choice")
                        .accessibility_label("Choice")
                        .indeterminate(self.0.is_none())
                        .checked(self.0 == Some(true))
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.0 = Some(*checked);
                            cx.notify();
                        })),
                )
                .on_children_prepainted(|bounds, _, _| {
                    assert_eq!(bounds[0].size, size(px(16.), px(20.)));
                })
        }
    }

    #[test]
    fn mixed_checked_and_empty_share_the_whole_line_hit_target_and_focus() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Choice(None));
        // Press above the glyph, inside the first line.
        cx.simulate_click(point(px(8.), px(1.)), Modifiers::default());
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).0, Some(true));
            w.draw(cx).clear(cx);
        });
        press(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, Some(false)));
        press(cx, "space");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, Some(true)));
    }

    #[test]
    fn grouped_marks_keep_distinct_names_and_states_when_accessibility_starts_late() {
        struct Choices;
        impl Render for Choices {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                crate::GroupBox::new()
                    .title("Columns")
                    .child(Checkbox::new("all").label("All").indeterminate(true))
                    .child(Checkbox::new("name").label("Name").checked(true).w(px(140.)))
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Choices);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for (label, state) in [("All", "Mixed"), ("Name", "True")] {
                let aria = nodes
                    .values()
                    .map(|node| &node["aria"])
                    .find(|a| a["label"] == label && a["role"] == "CheckBox")
                    .unwrap();
                assert_eq!(aria["toggled"], state);
            }
        });
    }
}
