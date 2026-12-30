mod embedded;

use std::borrow::Cow;
use std::sync::Arc;

pub(crate) use embedded::paint_glyph;
use embedded::{Glyph, InlineSvg};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
pub use treen_assets::{IconName, IconNamed};

use crate::{ActiveTheme as _, LayoutDirection, Sizable, Size};
use treen_theme::StatusColor;

pub(crate) fn status_icon(status: StatusColor) -> IconName {
    match status {
        StatusColor::Info => IconName::Info,
        StatusColor::Success => IconName::CircleCheck,
        StatusColor::Warning => IconName::TriangleAlert,
        StatusColor::Destructive => IconName::CircleX,
    }
}

pub(crate) trait DirectionIcons {
    fn forward(self) -> IconName;
    fn disclosure(self, open: bool) -> IconName;
}

impl DirectionIcons for LayoutDirection {
    fn forward(self) -> IconName {
        if self.is_rtl() {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        }
    }

    fn disclosure(self, open: bool) -> IconName {
        if open { IconName::ChevronDown } else { self.forward() }
    }
}

#[derive(Clone)]
enum Source {
    BuiltIn(IconName),
    Path(SharedString),
    Svg(Arc<InlineSvg>),
}

/// A monochrome SVG that inherits text size and color by default.
/// Use `.size(cx.theme().icon().i20)` for a themed size that scales with the window.
/// The five steps are `i12`, `i14`, `i16`, `i20` and `i24`.
/// Each unspecified dimension follows the font size unless an aspect ratio
/// determines it. [`Sizable::with_size`] overrides both dimensions.
/// Use [`gpui::img`] for multicolor SVGs, PNGs and other full-color images.
#[derive(Clone, IntoElement)]
#[must_use]
pub struct Icon {
    source: Source,
    // Most icons only need a size and a foreground color.
    style: Option<Box<StyleRefinement>>,
    color: Option<Hsla>,
    size: Option<Size>,
    transformation: Option<Transformation>,
}

impl Icon {
    /// Create an icon from a built-in name or an existing icon.
    pub fn new(icon: impl Into<Self>) -> Self {
        icon.into()
    }

    /// Load a monochrome SVG from the application's asset source.
    pub fn from_path(path: impl Into<SharedString>) -> Self {
        Self::from_source(Source::Path(path.into()))
    }

    /// Embed a monochrome SVG with `include_bytes!` or supply a `Vec<u8>`.
    /// These bytes are independent of the application's asset source.
    pub fn from_svg(bytes: impl Into<Cow<'static, [u8]>>) -> Self {
        Self::from_source(Source::Svg(Arc::new(InlineSvg::new(bytes.into()))))
    }

    fn from_source(source: Source) -> Self {
        Self {
            source,
            style: None,
            color: None,
            size: None,
            transformation: None,
        }
    }

    /// Apply a transformation to the rendered icon.
    pub fn transform(mut self, transformation: Transformation) -> Self {
        self.transformation = Some(transformation);
        self
    }

    /// Center this icon on a square background. The glyph keeps its own size.
    pub fn with_background(self, size: Pixels, background: Hsla) -> Div {
        crate::h_flex()
            .size(size)
            .flex_none()
            .justify_center()
            .bg(background)
            .child(self)
    }
}

impl<T: IconNamed> From<T> for Icon {
    fn from(icon: T) -> Self {
        match icon.embedded() {
            Some(name) => Self::from_source(Source::BuiltIn(name)),
            None => Self::from_path(icon.path()),
        }
    }
}

impl Styled for Icon {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }

    fn text_color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl Sizable for Icon {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = Some(size.into());
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = window.text_style();
        let color = self.color.unwrap_or(text.color);
        let size = self.size.map(|size| size.icon_length(cx.theme()));
        // Plain embedded glyphs need no hit testing or interactive styles.
        if let Source::BuiltIn(name) = self.source
            && self.style.is_none()
            && self.transformation.is_none()
        {
            return crate::style::graphic::square(size.unwrap_or(text.font_size), px(0.), move |bounds, window, cx| {
                paint_glyph(name, bounds, color, window, cx)
            })
            .into_any_element();
        }
        let mut icon = svg();
        if let Some(style) = self.style {
            icon.interactivity().base_style = style;
        }
        if let Some(size) = size {
            icon = icon.size(size);
        } else {
            let style = icon.style();
            if style.aspect_ratio.is_none() || (style.size.width.is_none() && style.size.height.is_none()) {
                style.size.width.get_or_insert(text.font_size.into());
                style.size.height.get_or_insert(text.font_size.into());
            }
        }
        let icon = icon.flex_shrink_0().text_color(color);

        let icon = match self.source {
            Source::BuiltIn(name) if self.transformation.is_none() => {
                return embedded::EmbeddedSvg {
                    svg: icon,
                    glyph: Glyph::BuiltIn(name),
                }
                .into_any_element();
            }
            Source::Svg(data) if self.transformation.is_none() => {
                return embedded::EmbeddedSvg {
                    svg: icon,
                    glyph: Glyph::Inline(data),
                }
                .into_any_element();
            }
            // GPUI owns the transformation matrix and its alpha multiplier.
            Source::BuiltIn(name) => icon.data(name.svg()),
            Source::Path(path) => icon.path(path),
            Source::Svg(data) => icon.data(&data.bytes),
        };
        icon.when_some(self.transformation, |s, t| s.with_transformation(t))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Icon, IconName, IconNamed, Source};
    use crate::{Alert, Button, Empty, StepperItem, menu::PopupMenuItem, table::RowAction, tests::themed_app};
    use gpui::{Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, px};
    use std::borrow::Cow;

    const MARK: &[u8] =
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6"/></svg>"#;

    enum AppIcon {
        Invoice,
    }

    impl IconNamed for AppIcon {
        fn path(self) -> SharedString {
            match self {
                Self::Invoice => "billing/invoice.svg".into(),
            }
        }
    }

    #[test]
    fn built_ins_carry_their_svg_and_host_icons_keep_their_paths() {
        assert!(matches!(
            Icon::new(IconName::Check).source,
            Source::BuiltIn(IconName::Check)
        ));
        assert!(matches!(Icon::from_path("icons/check.svg").source, Source::Path(p) if p == "icons/check.svg"));
        assert_ne!(IconName::Check.cache_key(), IconName::Check.path());
        assert!(matches!(Icon::new(AppIcon::Invoice).source, Source::Path(p) if p == "billing/invoice.svg"));
        let _ = Button::new("invoice").icon(AppIcon::Invoice);
        let _ = Empty::new("No invoices").icon(AppIcon::Invoice);
        let _ = StepperItem::new().icon(AppIcon::Invoice);
        let _ = PopupMenuItem::new("Invoice").icon(AppIcon::Invoice);
        let _ = RowAction::new("Invoice", AppIcon::Invoice, |_, _| {});
        let _ = Alert::info("ready", "Invoice ready").icon(AppIcon::Invoice);
    }

    #[test]
    fn themed_icon_sizes_follow_the_window_rem_and_keep_explicit_sizes() {
        use crate::{ActiveTheme as _, Sizable as _, Size};
        use gpui::size;

        struct Icons([f32; 5]);
        impl Render for Icons {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let icon = || Icon::new(IconName::Check);
                let i = cx.theme().icon();
                let expected = self.0;
                let scale = window.rem_size().as_f32() / 16.;
                div()
                    .flex()
                    .items_start()
                    .children([i.i12, i.i14, i.i16, i.i20, i.i24].map(|side| icon().size(side)))
                    .children([
                        icon().xsmall(),
                        icon().small(),
                        icon().with_size(Size::Medium),
                        icon().large(),
                    ])
                    .child(icon().with_size(px(20.)))
                    .child(icon().size_5())
                    .on_children_prepainted(move |bounds, _, _| {
                        for (i, side) in expected.into_iter().enumerate() {
                            let side = px(side * scale);
                            assert_eq!(bounds[i].size, size(side, side));
                        }
                        for (preset, step) in bounds[5..9].iter().zip([0, 1, 2, 4]) {
                            assert_eq!(preset.size, bounds[step].size);
                        }
                        assert_eq!(bounds[9].size, size(px(20.), px(20.)));
                        assert_eq!(bounds[10].size, size(px(20. * scale), px(20. * scale)));
                    })
            }
        }

        for (json, expected) in [
            ("{}", [12., 14., 16., 20., 24.]),
            (
                r#"{"tokens":{"icon":{"i12":10,"i14":12,"i16":18,"i20":22,"i24":26}}}"#,
                [10., 12., 18., 22., 26.],
            ),
        ] {
            let mut app = themed_app();
            app.update(|cx| treen_theme::apply(json, cx).unwrap());
            let (_, cx) = app.add_window_view(|_, _| Icons(expected));
            for rem in [16., 24.] {
                cx.update(|window, cx| {
                    window.set_rem_size(px(rem));
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
            }
        }
    }

    #[test]
    fn icon_dimensions_inherit_independently_and_respect_aspect_ratio_and_control_size() {
        use crate::Sizable;
        use gpui::size;

        struct Sizes;

        impl Render for Sizes {
            fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                w.set_rem_size(px(16.));
                let icon = || Icon::new(IconName::Check);
                let (icons, expected): (Vec<_>, Vec<_>) = [
                    (icon(), size(px(18.), px(18.))),
                    (icon().small(), size(px(14.), px(14.))),
                    (icon().small().opacity(0.5), size(px(14.), px(14.))),
                    (icon().w(px(21.)).h(px(17.)), size(px(21.), px(17.))),
                    (icon().size(px(24.)).small(), size(px(14.), px(14.))),
                    (icon().w(px(21.)), size(px(21.), px(18.))),
                    (Icon::from_svg(MARK).h(px(17.)), size(px(18.), px(17.))),
                    (icon().w(px(24.)).aspect_ratio(2.), size(px(24.), px(12.))),
                    (icon().h(px(25.)).aspect_square(), size(px(25.), px(25.))),
                ]
                .into_iter()
                .unzip();
                div()
                    .flex()
                    .items_start()
                    .text_lg()
                    .children(icons)
                    .on_children_prepainted(move |bounds, _, _| {
                        let actual: Vec<_> = bounds.iter().map(|b| b.size).collect();
                        assert_eq!(actual, expected);
                    })
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sizes);
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    struct Embedded;

    impl Render for Embedded {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .child(Icon::from_svg(MARK).size(px(17.)))
                .child(Icon::from_svg(MARK.to_vec()).size(px(23.)))
                .child(Icon::new(IconName::Save).size(px(19.)))
                .child(
                    Icon::new(IconName::Loader)
                        .transform(gpui::Transformation::alpha(0.5))
                        .size(px(21.)),
                )
                .child(Button::new("save").icon(IconName::Save).accessibility_label("Save"))
                .child(crate::Checkbox::new("checked").checked(true))
                .child(crate::Checkbox::new("mixed").indeterminate(true))
                .on_children_prepainted(|bounds, _, _| {
                    assert_eq!(bounds[0].size.width, px(17.));
                    assert_eq!(bounds[1].size.width, px(23.));
                    assert_eq!(bounds[2].size.width, px(19.));
                    assert_eq!(bounds[3].size.width, px(21.));
                })
        }
    }

    #[test]
    fn components_and_inline_svgs_work_without_an_asset_source() {
        assert!(matches!(Icon::from_svg(MARK).source, Source::Svg(data) if matches!(data.bytes, Cow::Borrowed(_))));
        let owned = Icon::from_svg(MARK.to_vec());
        let (Source::Svg(a), Source::Svg(b)) = (owned.clone().source, owned.source) else {
            unreachable!()
        };
        assert!(matches!(a.bytes, Cow::Owned(_)));
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Embedded);
        cx.simulate_accessibility_activation();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let nodes = crate::tests::accessibility_nodes(window);
            assert!(nodes.values().all(|node| node["aria"]["role"] != "Image"));
            assert!(
                nodes
                    .values()
                    .any(|node| { node["aria"]["role"] == "Button" && node["aria"]["label"] == "Save" })
            );
        });
    }

    #[test]
    fn matching_host_paths_and_built_ins_have_independent_atlas_entries() {
        use gpui::{AppContext as _, AssetSource, HeadlessAppContext, NoopTextSystem, size};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct Assets(AtomicUsize);

        impl AssetSource for Assets {
            fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
                assert_eq!(path, "icons/check.svg");
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(Some(Cow::Borrowed(MARK)))
            }

            fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
                Ok(vec!["icons/check.svg".into()])
            }
        }

        struct Both;

        impl Render for Both {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .child(Icon::new(IconName::Check))
                    .child(Icon::from_path("icons/check.svg"))
                    .child(Icon::new(IconName::Save))
            }
        }

        let assets = Arc::new(Assets(AtomicUsize::new(0)));
        let mut app = HeadlessAppContext::with_asset_source(Arc::new(NoopTextSystem::new()), assets.clone());
        let window = app
            .open_window(size(px(200.), px(100.)), |_, cx| cx.new(|_| Both))
            .unwrap();
        app.update_window(window.into(), |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .unwrap();
        assert_eq!(assets.0.load(Ordering::Relaxed), 1);
    }
}
