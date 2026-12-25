//! A group of controlled disclosures. Headers keep their identity when the list changes.

use crate::{
    ActiveTheme as _, Icon, LayoutDirection, Sizable, Size,
    collapsible::{Header, Reveal},
};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;
use treen_base::{AccordionEntry, AccordionOptions, OnAccordionChange};

/// A group of expandable sections. By default at most one section is open.
/// Up, Down, Home and End move focus. Enter or Space requests a change.
/// The group size applies to each item unless it has an explicit size.
/// Use [`Self::direction`] to override [`LayoutDirection::global`].
///
/// ```
/// use gpui::ParentElement;
/// use treen_ui::{Accordion, AccordionItem};
///
/// let settings = Accordion::new("settings")
///     .multiple(true)
///     .item(AccordionItem::new("sync", "Sync").open(true).child("Every hour"))
///     .item(AccordionItem::new("account", "Account").child("Local"))
///     .on_change(|keys, _, _| println!("{keys:?}"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Accordion {
    id: ElementId,
    options: AccordionOptions,
    reveal: Reveal,
    bordered: bool,
    heading_level: usize,
    size: Size,
    direction: Option<LayoutDirection>,
    items: Vec<AccordionItem>,
    change: Option<OnAccordionChange>,
    style: Option<Box<StyleRefinement>>,
}

impl Accordion {
    /// Create a group scoped by a stable ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: AccordionOptions::default(),
            reveal: Reveal::default(),
            bordered: false,
            heading_level: 3,
            size: Size::default(),
            direction: None,
            items: Vec::new(),
            change: None,
            style: None,
        }
    }

    /// Allow several sections to stay open. In single mode the first open item wins.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.options.multiple = multiple;
        self
    }

    /// Allow closing the final open panel (default true). When false and
    /// no item is open, show the first enabled item.
    pub fn collapsible(mut self, allow: bool) -> Self {
        self.options.required = !allow;
        self
    }

    /// Disable every header, leaving open panels and their children intact.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.options.disabled = disabled;
        self
    }

    /// Set the accessible level of each header. Levels begin at one and default to three.
    pub fn heading_level(mut self, level: usize) -> Self {
        self.heading_level = level.max(1);
        self
    }

    /// Wrap the sections in a shared rounded border and inset their contents.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Override the application's layout direction for this control.
    pub fn direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Animate height changes unless the host reduces motion.
    pub fn animated(mut self, animated: bool) -> Self {
        self.reveal.animated = animated;
        self
    }

    /// Keep closed panels' layout state while excluding them from input and accessibility.
    pub fn keep_mounted(mut self, keep: bool) -> Self {
        self.reveal.keep = keep;
        self
    }

    /// Append one section.
    pub fn item(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }

    /// Append sections in display order.
    pub fn items(mut self, items: impl IntoIterator<Item = AccordionItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Receive the proposed set of open keys. The host supplies the next frame's open flags.
    pub fn on_change(mut self, change: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self {
        self.change = Some(Rc::new(change));
        self
    }
}

impl Sizable for Accordion {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Accordion {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

/// A labeled header and its panel content.
///
/// GPUI [`Styled`] methods apply to the whole section. Style the title row,
/// hover state and panel separately when they need different treatments.
///
/// ```
/// use gpui::{ParentElement, Styled};
/// use treen_ui::{Accordion, AccordionItem, LayoutDirection, Sizable};
///
/// let group = Accordion::new("details")
///     .direction(LayoutDirection::Rtl)
///     .small()
///     .item(AccordionItem::new("sync", "المزامنة")
///         .large()
///         .rounded_md()
///         .title_style(|s| s.px_3())
///         .hover(|s| s.font_weight(gpui::FontWeight::SEMIBOLD))
///         .content_style(|s| s.p_3().text_sm())
///         .child("كل ساعة"));
/// ```
pub struct AccordionItem {
    entry: AccordionEntry,
    header: Header,
    size: Option<Size>,
    style: Option<Box<StyleRefinement>>,
    content_style: Option<Box<StyleRefinement>>,
    children: Vec<AnyElement>,
}

impl AccordionItem {
    /// Use a stable, unique key independent of the translated label.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            entry: AccordionEntry {
                key: key.into(),
                open: false,
                disabled: false,
            },
            header: Header::accordion(label.into()),
            size: None,
            style: None,
            content_style: None,
            children: Vec::new(),
        }
    }

    /// A leading icon next to the title.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.header.icon = Some(icon.into());
        self
    }

    /// A custom non-interactive title, retaining the original accessible label.
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.header.title = Some(title.into_any_element());
        self
    }

    /// Style the trigger row that contains the label, leading icon and chevron.
    pub fn title_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.header.title_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }

    /// Replace the default underline when hovering over an enabled header.
    pub fn hover(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.header.hover_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }

    /// Style the panel containing the expanded content.
    pub fn content_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.content_style = Some(Box::new(style(StyleRefinement::default())));
        self
    }

    /// Supply the current expansion state.
    pub fn open(mut self, open: bool) -> Self {
        self.entry.open = open;
        self
    }

    /// Disable activation of this header.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.entry.disabled = disabled;
        self
    }
}

/// Override the group size for just this section.
impl Sizable for AccordionItem {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = Some(size.into());
        self
    }
}

/// Apply layout and decoration to this heading and its panel as one section.
impl Styled for AccordionItem {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl FluentBuilder for AccordionItem {}

impl ParentElement for AccordionItem {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

impl RenderOnce for Accordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let space = cx.theme().space();
        let inset = if self.bordered { space.s16 } else { Pixels::ZERO };
        let (group, sections) = treen_base::accordion(
            self.id.clone(),
            &self.items,
            |item| &item.entry,
            self.options,
            self.change,
            window,
            cx,
        );
        let direction = self.direction.unwrap_or_else(|| LayoutDirection::global(cx));
        let border = cx.theme().border;
        let mut group = group
            .w_full()
            .flex()
            .flex_col()
            .when(self.direction.is_some() || direction.is_rtl(), |s| {
                s.text_align(direction.text_align())
            })
            .border_color(border)
            .when(self.bordered, |s| {
                s.border_1().rounded(cx.theme().radius().r10).overflow_hidden()
            });
        if let Some(style) = self.style {
            group.style().refine(&style);
        }
        window.with_id(self.id, |w| {
            // Keep headings and panels as keyed siblings. A separator on the
            // next heading stays outside the preceding panel's animation.
            for (i, (item, (button, panel))) in self.items.into_iter().zip(sections).enumerate() {
                let open = panel.is_some();
                let size = item.size.unwrap_or(self.size);
                let panel = panel.map(|panel| {
                    let mut panel = item.header.panel(panel).px(inset).pb(space.s10);
                    if let Some(style) = item.content_style {
                        panel.style().refine(&style);
                    }
                    panel
                });
                let key = item.entry.key;
                let header = div()
                    .id(key.clone())
                    .role(Role::Heading)
                    .aria_level(self.heading_level)
                    .flex_none()
                    .px(inset)
                    .when(i > 0, |s| s.border_t_1().border_color(border))
                    .child(item.header.render(button, open, size, direction, w, cx));
                let content = self.reveal.render(key.into(), panel, item.children, w, cx);
                group = if let Some(style) = item.style {
                    let section = div().flex_none().flex().flex_col().map(crate::overrides(&style));
                    group.child(section.child(header).children(content))
                } else {
                    group.child(header).children(content)
                };
            }
            group
        })
    }
}

#[cfg(test)]
mod tests;
