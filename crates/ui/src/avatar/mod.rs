//! Avatars show a picture, custom fallback text or the first letter of a name.

use gpui::*;
use unicode_segmentation::UnicodeSegmentation as _;

use crate::ActiveTheme as _;

/// A profile image with a text fallback.
#[derive(IntoElement, Default)]
#[must_use]
pub struct Avatar {
    src: Option<ImageSource>,
    description: Option<(ElementId, SharedString)>,
    name: SharedString,
    fallback: Option<SharedString>,
    style: StyleRefinement,
}

impl Avatar {
    /// Create an avatar without an image or name.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name an informative image. Omit this when a neighboring label already names the person.
    pub fn accessible_image(mut self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        self.description = Some((id.into(), label.into()));
        self
    }

    /// Center-crop a GPUI image to the avatar. If loading fails, show the fallback text.
    pub fn src(mut self, source: impl Into<ImageSource>) -> Self {
        self.src = Some(source.into());
        self
    }

    /// Use the first non-blank grapheme of the name for the initial.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    /// Use this text verbatim when the picture is missing or fails to load.
    pub fn fallback(mut self, text: impl Into<SharedString>) -> Self {
        self.fallback = Some(text.into());
        self
    }
}

impl crate::Sizable for Avatar {
    fn with_size(self, size: impl Into<crate::Size>) -> Self {
        match size.into() {
            crate::Size::XSmall | crate::Size::Small => self.size(rems(1.5)).text_xs(),
            crate::Size::Medium => self.size(rems(2.)).text_sm(),
            crate::Size::Large => self.size(rems(2.5)).text_sm(),
            crate::Size::Size(side) => self.size(side),
        }
    }
}

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut avatar = div()
            .flex()
            .items_center()
            .justify_center()
            .size(rems(2.))
            .flex_none()
            .rounded_full()
            .bg(cx.theme().muted)
            .text_sm()
            .text_color(cx.theme().muted_foreground);
        avatar.style().refine(&self.style);
        let avatar = if let Some(src) = self.src {
            let mut photo = img(src).size_full().aspect_square().object_fit(ObjectFit::Cover);
            if !self.fallback.as_ref().unwrap_or(&self.name).is_empty() {
                photo = photo
                    .flex()
                    .items_center()
                    .justify_center()
                    .with_fallback(move || avatar_text(&self.name, self.fallback.clone()).into_any_element());
            }
            photo.style().corner_radii = avatar.style().corner_radii.clone();
            avatar.child(photo)
        } else {
            avatar.child(avatar_text(&self.name, self.fallback))
        };
        match self.description {
            Some((id, name)) => avatar.id(id).role(Role::Image).aria_label(name).into_any_element(),
            None => avatar.into_any_element(),
        }
    }
}

fn avatar_text(name: &str, fallback: Option<SharedString>) -> SharedString {
    fallback.unwrap_or_else(|| {
        name.trim_start()
            .graphemes(true)
            .next()
            .unwrap_or_default()
            .to_uppercase()
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::{Avatar, avatar_text};
    use crate::{Sizable as _, tests::themed_app};
    use gpui::{
        Context, ImageCacheError, ImageSource, IntoElement, ParentElement, Render, Styled, Window, div, px, size,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn initials_are_uppercase_unicode_and_empty_names_stay_empty() {
        for (name, expected) in [
            ("alex", "A"),
            ("Éva", "É"),
            ("e\u{301}va", "E\u{301}"),
            ("ßeta", "SS"),
            ("  李明", "李"),
            ("👩🏽‍💻 Ada", "👩🏽‍💻"),
            ("\t  ", ""),
            ("", ""),
        ] {
            assert_eq!(avatar_text(name, None).as_ref(), expected);
        }
    }

    #[test]
    fn the_latest_name_supplies_the_initial_unless_fallback_is_explicit() {
        let renamed = Avatar::new().name("Ada").name("Grace");
        assert_eq!(avatar_text(&renamed.name, renamed.fallback).as_ref(), "G");
        for value in ["AL", "", " e\u{301} "] {
            let custom = Avatar::new().fallback(value).name("Grace");
            assert_eq!(avatar_text(&custom.name, custom.fallback).as_ref(), value);
        }
    }

    #[test]
    fn wide_images_and_failed_loads_keep_the_requested_avatar_size() {
        struct Pictures {
            wide: ImageSource,
            broken: ImageSource,
        }

        impl Render for Pictures {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .child(Avatar::new().src(self.wide.clone()).size(px(48.)))
                    .child(Avatar::new().src(self.broken.clone()).name("Ada").fallback("AL"))
                    .child(Avatar::new().src(self.broken.clone()))
                    .child(Avatar::new().name("Éva"))
                    .child(Avatar::new().small().name("Jo"))
                    .child(Avatar::new().large().name("Sam"))
                    .on_children_prepainted(|bounds, _, _| {
                        assert_eq!(bounds.len(), 6);
                        for (item, side) in bounds.iter().zip([48., 32., 32., 32., 24., 40.]) {
                            assert_eq!(item.size, size(px(side), px(side)));
                        }
                    })
            }
        }

        let mut app = themed_app();
        let called = Arc::new(AtomicBool::new(false));
        let failed = called.clone();
        let (_, cx) = app.add_window_view(|_, cx| {
            let wide = cx.svg_renderer().render_single_frame(
                br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20"><rect width="80" height="20"/></svg>"#,
                1.,
            ).unwrap();
            Pictures {
                wide: wide.into(),
                broken: ImageSource::Custom(Arc::new(move |_, _| {
                    failed.store(true, Ordering::Relaxed);
                    Some(Err(ImageCacheError::Asset("Missing image".into())))
                })),
            }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(called.load(Ordering::Relaxed));
    }
}
