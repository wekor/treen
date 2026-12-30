//! A named loader icon that stays still when the system requests reduced motion.

mod loader;

use crate::{ActiveTheme as _, Icon, IconName, Sizable, Size};
use gpui::*;
use loader::AnimatedLoader;

/// An indeterminate progress indicator that inherits the surrounding text color.
#[derive(IntoElement)]
#[must_use]
pub struct Spinner {
    id: ElementId,
    size: Size,
    color: Option<Hsla>,
}

impl Default for Spinner {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    /// Use the call site as the default ID. In a loop, give each spinner or its row a stable [ID](Self::id).
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            size: Size::Medium,
            color: None,
        }
    }

    /// Distinguish sibling spinners created at the same call site.
    ///
    /// ```no_run
    /// # use treen_ui as treen;
    /// use gpui::{ParentElement, div};
    /// use treen::Spinner;
    ///
    /// let downloads = ["report", "chart"];
    /// let indicators = div().children(downloads.map(|file| Spinner::new().id(file)));
    /// ```
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Override the inherited text color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl Sizable for Spinner {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let icon = if let Some(rotation) = rotation(cx) {
            AnimatedLoader::new(self.size.icon_length(cx.theme()), color, rotation, cx).into_any_element()
        } else {
            Icon::new(IconName::Loader)
                .with_size(self.size)
                .text_color(color)
                .into_any_element()
        };
        if window.is_a11y_active() {
            treen_base::feedback::progress(self.id, Some(crate::tr("common.loading").into()), None, window)
                .flex_none()
                .size(self.size.icon_length(cx.theme()))
                .child(icon)
                .into_any_element()
        } else {
            icon
        }
    }
}

fn rotation(cx: &App) -> Option<TimedTransformation> {
    if cx.reduce_motion() {
        return None;
    }
    let period = cx.theme().motion_tokens().loading.spinner;
    Some(TimedTransformation::rotation(period, Transformation::default()).with_rotation_easing(Easing::EaseInOut))
}

#[cfg(test)]
mod tests {
    use super::Spinner;
    use crate::{ActiveTheme as _, Sizable, tests::themed_app};
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px, size};

    #[test]
    fn the_theme_sets_the_svg_period_unless_motion_is_reduced() {
        use gpui::{Easing, TimedTransformation, Transformation};
        use std::time::Duration;

        let app = themed_app();
        app.update(|cx| {
            let period = Duration::from_millis(460);
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.motion.loading.spinner = period;
            config.resolve().unwrap().install(cx);
            let expected = TimedTransformation::rotation(period, Transformation::default())
                .with_rotation_easing(Easing::EaseInOut);
            assert_eq!(super::rotation(cx), Some(expected));
            cx.set_reduce_motion(true);
            assert_eq!(super::rotation(cx), None);
        });
    }

    struct Loaders;

    impl Render for Loaders {
        fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            w.set_rem_size(px(16.));
            div()
                .flex()
                .items_start()
                .child(Spinner::new().small())
                .child(Spinner::new().with_size(px(21.)))
                .on_children_prepainted(|bounds, w, cx| {
                    let side = cx.theme().icon().i14.to_pixels(w.rem_size());
                    assert_eq!(bounds[0].size, size(side, side));
                    assert_eq!(bounds[1].size, size(px(21.), px(21.)));
                })
        }
    }

    #[test]
    fn sibling_loaders_keep_separate_accessible_names_and_sizes() {
        let mut app = themed_app();
        app.update(|cx| treen_theme::apply(r#"{"tokens":{"icon":{"i14":18}}}"#, cx).unwrap());
        let (_, cx) = app.add_window_view(|_, _| Loaders);
        cx.update(|w, cx| {
            assert!(!w.is_a11y_active());
            w.draw(cx).clear(cx);
        });
        cx.simulate_accessibility_activation();
        for reduced in [false, true] {
            cx.update(|w, cx| {
                cx.set_reduce_motion(reduced);
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = crate::tests::accessibility_nodes(w);
                let loading = crate::tr("common.loading");
                let count = nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "ProgressIndicator" && n["aria"]["label"] == loading)
                    .count();
                assert_eq!(count, 2);
            });
        }
    }

    struct Downloads(&'static [&'static str]);

    impl Render for Downloads {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().children(self.0.iter().map(|&id| Spinner::new().id(id)))
        }
    }

    #[test]
    fn repeated_loaders_keep_their_accessible_ids_when_reordered() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Downloads(&[]));
        cx.simulate_accessibility_activation();
        let mut ids = |order| {
            view.update(cx, |view, cx| {
                view.0 = order;
                cx.notify();
            });
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                crate::tests::accessibility_nodes(w)
                    .values()
                    .filter(|node| node["aria"]["role"] == "ProgressIndicator")
                    .map(|node| node["accesskit_id"].as_str().unwrap().to_owned())
                    .collect::<std::collections::BTreeSet<_>>()
            })
        };
        let both = ids(&["file", "folder"]);
        assert_eq!(both.len(), 2);
        assert_eq!(ids(&["folder", "file"]), both);
        let mut singles = ids(&["file"]);
        singles.extend(ids(&["folder"]));
        assert_eq!(singles, both);
    }

    #[test]
    fn rotation_does_not_schedule_view_redraws() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Loaders);
        cx.update(|w, cx| {
            cx.set_reduce_motion(false);
            w.draw(cx).clear(cx);
            assert_eq!(w.simulate_next_frame(cx), 0);
        });
    }
}
