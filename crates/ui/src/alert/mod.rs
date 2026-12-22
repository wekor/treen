//! Inline alerts group the title and message into one accessible description.
//! An optional action stays independently reachable even when the alert is announced.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_theme::StatusColor;

use crate::style::{LABEL_MARK_SIZE, LabelMetrics};
use crate::{ActiveTheme as _, Icon, IconName};

pub(crate) fn status_icon(status: StatusColor) -> IconName {
    match status {
        StatusColor::Info => IconName::Info,
        StatusColor::Success => IconName::CircleCheck,
        StatusColor::Warning => IconName::TriangleAlert,
        StatusColor::Destructive => IconName::CircleX,
    }
}

/// Keep the message on one node and leave its action independently focusable.
pub(crate) fn message_root(
    id: impl Into<ElementId>,
    title: Option<&SharedString>,
    message: &SharedString,
    live: accesskit::Live,
    window: &Window,
) -> Stateful<Div> {
    let role = if live == accesskit::Live::Assertive {
        Role::Alert
    } else {
        Role::Status
    };
    div().id(id).role(role).when(window.is_a11y_active(), |root| {
        let label = match title {
            Some(title) if message.is_empty() => title.clone(),
            Some(title) => format!("{title}\n{message}").into(),
            None => message.clone(),
        };
        root.aria_label(label)
            .a11y_synthetic_children(move |tree| tree.parent_node().set_live(live))
    })
}

/// An inline status message with an optional title and action.
#[derive(IntoElement)]
#[must_use]
pub struct Alert {
    id: ElementId,
    status: Option<StatusColor>,
    icon: Icon,
    title: Option<SharedString>,
    message: SharedString,
    message_style: Option<(Hsla, Pixels)>,
    action: Option<AnyElement>,
    announce: bool,
    style: StyleRefinement,
}

impl Alert {
    /// Create a neutral alert.
    pub fn new(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            status: None,
            icon: IconName::Info.into(),
            title: None,
            message: message.into(),
            message_style: None,
            action: None,
            announce: false,
            style: StyleRefinement::default(),
        }
    }

    fn with(mut self, status: StatusColor) -> Self {
        self.status = Some(status);
        self.icon(status_icon(status))
    }

    /// Replace the status glyph while keeping the alert's colors and announcement behavior.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = icon.into();
        self
    }

    /// Create an informational alert.
    pub fn info(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self::new(id, message).with(StatusColor::Info)
    }

    /// Create a success alert.
    pub fn success(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self::new(id, message).with(StatusColor::Success)
    }

    /// Create a warning alert.
    pub fn warning(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self::new(id, message).with(StatusColor::Warning)
    }

    /// Create an error alert. Use [`Self::announce`] to request immediate announcement.
    pub fn error(id: impl Into<ElementId>, message: impl Into<SharedString>) -> Self {
        Self::new(id, message).with(StatusColor::Destructive)
    }

    /// Reserve interruptions for errors that require an immediate response.
    pub fn announce(mut self) -> Self {
        self.announce = true;
        self
    }

    /// Set the title or clear it with an empty string.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let title = title.into();
        self.title = (!title.is_empty()).then_some(title);
        self
    }

    /// Style the body independently of the status icon and title.
    pub fn message_style(mut self, color: Hsla, line_height: Pixels) -> Self {
        self.message_style = Some((color, line_height));
        self
    }

    /// Place an independently accessible action to the right of the message.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl Styled for Alert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Alert {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (fg, words) = match self.status {
            None => (t.card_foreground, t.muted_foreground),
            Some(status) => {
                let ink = t.status(status).text;
                let message = match status {
                    StatusColor::Info | StatusColor::Destructive => ink.opacity(0.9),
                    StatusColor::Success | StatusColor::Warning => ink,
                };
                (ink, message)
            }
        };
        let metrics = LabelMetrics::new(window, t);
        let first_line = match (self.title.as_ref(), self.message_style) {
            (None, Some((_, height))) => height,
            _ => metrics.height,
        };
        let live = if self.announce {
            accesskit::Live::Assertive
        } else {
            accesskit::Live::Off
        };
        let mut root = message_root(self.id, self.title.as_ref(), &self.message, live, window)
            .w_full()
            .flex()
            .items_start()
            .gap(t.space().md)
            .px(t.space().lg)
            .py(t.space().md)
            .rounded(t.radius().lg)
            .border_1()
            .border_color(t.border)
            .bg(t.card)
            .text_color(fg)
            .text_size(metrics.text_size)
            .line_height(metrics.height);
        root.style().refine(&self.style);
        root.child(
            // Center the icon on the first line even when the message wraps.
            div()
                .flex_none()
                .h(first_line)
                .flex()
                .items_center()
                .text_size(LABEL_MARK_SIZE)
                .child(self.icon),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(t.space().xxs)
                .when_some(self.title, |d, title| {
                    d.child(div().font_weight(FontWeight::MEDIUM).child(title))
                })
                .when(!self.message.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(words)
                            .when_some(self.message_style, |d, (color, height)| {
                                d.text_color(color).line_height(height)
                            })
                            .child(self.message),
                    )
                }),
        )
        .when_some(self.action, |d, action| {
            // Align a compact button with the first line.
            d.child(
                div()
                    .id("alert-action")
                    .flex_none()
                    .mt(-t.space().xxs)
                    // Keep the action reachable without announcing it as another error.
                    .when(self.announce, |d| {
                        d.role(Role::Group).a11y_synthetic_children(|tree| {
                            tree.parent_node().set_live(accesskit::Live::Off);
                        })
                    })
                    .child(action),
            )
        })
    }
}

/// Announce a page or card error. For repeated messages at the same call site,
/// use `Alert::error(row_id, message).announce()` with a stable ID per row.
#[track_caller]
pub fn error_alert(message: impl Into<SharedString>) -> AnyElement {
    let message = message.into();
    let id = (ElementId::from(std::panic::Location::caller()), message.clone());
    Alert::error(id, message).announce().into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Alert, error_alert};
    use crate::{
        Button,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

    #[test]
    fn an_empty_title_takes_no_space_and_long_messages_wrap() {
        struct Narrow;
        impl Render for Narrow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(160.))
                    .flex()
                    .flex_col()
                    .child(Alert::new("plain", "Saved"))
                    .child(Alert::new("untitled", "Saved").title("Old").title(""))
                    .child(Alert::new("details", "The changes were saved to this device."))
                    .on_children_prepainted(|bounds, _, _| {
                        let [plain, untitled, details] = bounds.as_slice() else {
                            panic!("expected three alerts")
                        };
                        assert_eq!(untitled.size, plain.size);
                        assert_eq!(details.size.width, plain.size.width);
                        assert!(details.size.height > plain.size.height);
                    })
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Narrow);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }

    #[derive(Default)]
    struct Notices {
        retries: usize,
    }

    impl Render for Notices {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(error_alert("Offline"))
                .child(error_alert("Offline"))
                .child(Alert::info("status", "").title("Pending"))
                .child(
                    Alert::error("upload", "Timeout").title("Upload").announce().action(
                        Button::new("retry")
                            .label("Retry")
                            .on_click(cx.listener(|this, _, _, _| this.retries += 1)),
                    ),
                )
        }
    }

    #[test]
    fn identical_errors_are_distinct_and_an_announced_alert_keeps_its_action() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Notices::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let mut labels = nodes
                .values()
                .filter(|node| node["aria"]["role"] == "Alert")
                .map(|node| node["aria"]["label"].as_str().unwrap())
                .collect::<Vec<_>>();
            labels.sort_unstable();
            assert_eq!(labels, ["Offline", "Offline", "Upload\nTimeout"]);
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| { node["aria"]["role"] == "Status" && node["aria"]["label"] == "Pending" })
                    .count(),
                1
            );
            assert!(
                nodes
                    .values()
                    .any(|node| node["aria"]["role"] == "Button" && node["aria"]["label"] == "Retry")
            );
            w.focus_next(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).retries, 1));
    }
}
