//! Single-column component documentation. The live example, its usage and the remaining variants
//! each have an independent preview/code selection.

use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::rust_i18n;
use treen::theme::ActiveTheme as _;
use treen::theme::StatusColor;
use treen::{Button, ScrollableElement as _, Sizable as _, Tab, TabBar};

use super::{Component, Gallery};
use crate::{pages::Variant, tr};

const CONTENT_WIDTH: Pixels = px(764.);

impl Gallery {
    pub(super) fn detail(&self, page: Component, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let variants = page.variants();
        let sections = [(0, &variants[0]), (0, page.usage())]
            .into_iter()
            .chain(variants.iter().enumerate().skip(1));
        let viewport = div()
            .id(("docs", page as usize))
            .size_full()
            .flex()
            .flex_col()
            .px(cx.theme().space().s32)
            .pb(px(64.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.detail)
            .child(
                self.header(cx)
                    .w_full()
                    .max_w(CONTENT_WIDTH)
                    .mx_auto()
                    .pb(cx.theme().space().s24),
            )
            .children(
                sections
                    .enumerate()
                    .map(|(section, (index, variant))| self.section(page, section, index, variant, window, cx)),
            )
            .vertical_scrollbar(&self.detail);
        div().flex_1().min_w_0().h_full().child(viewport)
    }

    fn section(
        &self,
        page: Component,
        section: usize,
        index: usize,
        variant: &Variant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let space = cx.theme().space();
        let show_code = self.code_sections.contains(&section);
        let snippet = (variant.code)(&self.examples);
        let tabs = TabBar::new("mode")
            .small()
            .w(px(if &*rust_i18n::locale() == "en" { 142. } else { 112. }))
            .selected_index(usize::from(show_code))
            .child(Tab::new().label(tr("preview")))
            .child(Tab::new().label(tr("code")))
            .on_select(cx.listener(move |gallery, &mode, _, cx| {
                if mode == 1 {
                    gallery.code_sections.insert(section);
                } else {
                    gallery.code_sections.remove(&section);
                }
                cx.notify();
            }));
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .when(section != 0 || variant.standalone, |bar| {
                bar.child(
                    div()
                        .flex_1()
                        .map(|title| {
                            if variant.standalone {
                                title.text_lg()
                            } else {
                                title.text_xl()
                            }
                        })
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr(variant.title)),
                )
            })
            .child(tabs)
            .child(div().ml(space.s8).child(Button::copy("copy-code", snippet)));
        let panel = div()
            .w_full()
            .rounded(cx.theme().radius().r10)
            .border_1()
            .border_color(cx.theme().border);
        let panel = if show_code {
            panel
                .bg(cx.theme().muted.opacity(0.46))
                .px(space.s24)
                .py(space.s16)
                .child(code(snippet, cx))
        } else if page == Component::Typography {
            let preview = self.examples.render(page, variant, index, false, window, cx);
            panel.p(space.s24).child(preview)
        } else {
            let preview = self.examples.render(page, variant, index, false, window, cx);
            let height = match page {
                Component::Slider if index == 2 => 204.,
                Component::Accordion => 284.,
                Component::Stepper if index == 2 => 296.,
                Component::Stepper if variant.title == "examples.sizes" => 212.,
                Component::Tabs if variant.title == "examples.tab_styles" => 304.,
                Component::Tabs if variant.title == "examples.tabs_panel" => 190.,
                Component::Tabs if variant.title == "examples.tabs_vertical" => 172.,
                Component::Calendar => 344.,
                Component::Table if variant.standalone => 362.,
                Component::Resizable if variant.standalone => 264.,
                Component::DatePicker if variant.standalone => 196.,
                Component::Command if section == 0 => 300.,
                Component::VirtualList | Component::Table | Component::Chart => 332.,
                Component::Icon if section == 0 => 246.,
                Component::Sidebar if section == 0 => 294.,
                Component::Sidebar if index == 4 => 336.,
                Component::Card | Component::Empty => 240.,
                Component::Tree | Component::Sidebar | Component::Scrollbar | Component::Resizable => 188.,
                _ if section == 0 => 202.,
                _ => 142.,
            };
            let width = match page {
                Component::Slider
                | Component::Collapsible
                | Component::Input
                | Component::NumberInput
                | Component::Textarea
                | Component::Select
                | Component::Separator => 336.,
                Component::Accordion
                | Component::Alert
                | Component::DescriptionList
                | Component::Stepper
                | Component::Tabs => 480.,
                _ => 764.,
            };
            panel
                .flex()
                .items_center()
                .justify_center()
                .h(px(height))
                .px(space.s24)
                .py(space.s16)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_full()
                        .max_w(px(width))
                        .child(preview),
                )
        };
        div()
            .id((page.title(), section))
            .flex_none()
            .flex()
            .flex_col()
            .gap(space.s12)
            .w_full()
            .max_w(CONTENT_WIDTH)
            .mx_auto()
            .mb(px(32.))
            .child(toolbar)
            .child(panel)
            .when(page == Component::Chart && section == 0, |section| {
                section.child(crate::pages::chart::reference(&self.examples, cx))
            })
    }
}

fn code(snippet: &'static str, cx: &App) -> treen::Typography {
    let theme = cx.theme();
    let mut highlights = Vec::new();
    let mut quotes = snippet.match_indices('"');
    if snippet.starts_with("use ") {
        highlights.push((
            0..3,
            HighlightStyle {
                color: Some(theme.status(StatusColor::Info).text),
                ..Default::default()
            },
        ));
    }
    while let (Some((start, _)), Some((end, _))) = (quotes.next(), quotes.next()) {
        highlights.push((
            start..end + 1,
            HighlightStyle {
                color: Some(theme.status(StatusColor::Success).text),
                ..Default::default()
            },
        ));
    }
    treen::Typography::body(snippet)
        .font_family(theme.font().mono.clone())
        .with_highlights(highlights)
        .selectable(true)
}
