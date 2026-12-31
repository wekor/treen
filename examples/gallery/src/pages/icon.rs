//! Search the complete catalog and copy an icon expression.

use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{Button, ButtonVariants as _, Icon, IconName, InputEvent, InputState, Sizable as _};

use super::{Preview, Variant, inline, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", Icon::new(IconName::Search));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.basic",
        |_, cx| {
            inline(cx)
                .children([IconName::Box, IconName::Layers, IconName::Shapes].map(Icon::new))
                .into_any_element()
        },
        |_| {
            r#"let icons = [IconName::Box, IconName::Layers, IconName::Shapes];
treen::h_flex().gap_2().children(icons.map(Icon::new))"#
        },
    ),
    variant(
        "examples.sizes_backgrounds",
        sizes,
        |_| "Icon::new(IconName::Calendar).size(cx.theme().icon().i20)",
    ),
    variant("examples.monochrome_svg", custom, |_| r#"Icon::from_path("mark.svg")"#),
    variant("examples.full_catalog", catalog, |_| {
        r#"let icons = IconName::ALL.iter().copied().map(Icon::new);
treen::h_flex().flex_wrap().gap_3().children(icons)"#
    }),
];

const COLUMNS: usize = 12;
const PAGE_SIZE: usize = COLUMNS * 2;

pub(crate) struct Catalog {
    pub(crate) query: Entity<InputState>,
    matches: Vec<IconName>,
    selected: usize,
}

impl Catalog {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder(tr("find_icon")));
        cx.subscribe(&query, |this, field, event, cx| {
            if matches!(event, InputEvent::Change) {
                let Some(icons) = this.examples.icons.get_mut() else {
                    return;
                };
                icons.matches = search(&field.read(cx).value());
                icons.selected = 0;
                cx.notify();
            }
        })
        .detach();
        Self {
            query,
            matches: IconName::ALL.to_vec(),
            selected: 0,
        }
    }

    pub(crate) fn selected(&self) -> Option<IconName> {
        self.matches.get(self.selected).copied()
    }
}

fn search(query: &str) -> Vec<IconName> {
    let query = query.trim().to_ascii_lowercase();
    let query = query
        .trim_start_matches("iconname::")
        .trim_start_matches("icons/")
        .trim_end_matches(".svg")
        .replace(['-', '_', ' '], "");
    if query.is_empty() {
        return IconName::ALL.to_vec();
    }
    let mut matches = Vec::new();
    for &name in IconName::ALL {
        let stem = name.path().trim_start_matches("icons/").trim_end_matches(".svg");
        let key = stem.replace('-', "");
        if key == query {
            matches.insert(0, name);
        } else if key.contains(&query) {
            matches.push(name);
        }
    }
    matches
}

fn catalog(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let space = cx.theme().space();
    let icons = preview.examples.icons.get_or_init(|| Catalog::new(preview.window, cx));
    let total = icons.matches.len();
    let start = icons.selected / PAGE_SIZE * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let choose = |index| {
        cx.listener(move |this, _, _, cx| {
            let Some(icons) = this.examples.icons.get_mut() else {
                return;
            };
            icons.selected = index;
            cx.notify();
        })
    };
    let muted = cx.theme().muted_foreground;
    let range = if total <= PAGE_SIZE {
        total.to_string()
    } else {
        format!("{}–{end} / {total}", start + 1)
    };
    let header = inline(cx)
        .w_full()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(treen::search_input(&icons.query, cx).cleanable(true)),
        )
        .child(div().mx(space.s8).text_xs().text_color(muted).child(range))
        .child(
            Button::new("previous-icons")
                .outline()
                .small()
                .icon(IconName::ChevronLeft)
                .tooltip(tr("previous_icons"))
                .disabled(start == 0)
                .on_click(choose(start.saturating_sub(PAGE_SIZE))),
        )
        .child(
            Button::new("next-icons")
                .outline()
                .small()
                .icon(IconName::ChevronRight)
                .tooltip(tr("next_icons"))
                .disabled(end == total)
                .on_click(choose(end)),
        );
    let mut body = div().w_full().flex().flex_col().gap(space.s16).child(header);
    let Some(selected) = icons.selected() else {
        return body
            .child(inline(cx).h(px(130.)).text_color(muted).child(tr("no_icons")))
            .into_any_element();
    };

    let rows = icons.matches[start..end]
        .chunks(COLUMNS)
        .enumerate()
        .map(|(row, names)| {
            inline(cx)
                .gap(space.s12)
                .children(names.iter().enumerate().map(|(col, &name)| {
                    Button::new(name.path())
                        .ghost()
                        .icon(name)
                        .tooltip(name.name())
                        .selected(name == selected)
                        .on_click(choose(start + row * COLUMNS + col))
                }))
        });
    body = body.child(
        div()
            .h(px(84.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(space.s8)
            .children(rows),
    );
    let code: SharedString = format!("Icon::new(IconName::{selected:?})").into();
    body.child(
        inline(cx)
            .text_xs()
            .child(
                div()
                    .font_family(cx.theme().font().mono.clone())
                    .min_w_0()
                    .truncate()
                    .child(treen::selectable_text("icon-code", code.clone())),
            )
            .child(Button::copy(code.clone(), code))
            .child(
                div()
                    .ml(space.s12)
                    .min_w_0()
                    .truncate()
                    .text_color(muted)
                    .child(treen::selectable_text("icon-path", selected.path())),
            ),
    )
    .into_any_element()
}

fn sizes(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let t = cx.theme();
    let icon = t.icon();
    let calendar = |size| Icon::new(IconName::Calendar).size(size);
    inline(cx)
        .gap(t.space().s16)
        .children([icon.i12, icon.i14, icon.i16, icon.i20, icon.i24].map(calendar))
        .child(div().mx(t.space().s8).h(t.space().s24).w(px(1.)).bg(t.border))
        .child(
            calendar(icon.i16)
                .with_background(px(36.), t.secondary)
                .rounded(t.radius().r8),
        )
        .child(
            calendar(icon.i16)
                .text_color(t.primary_foreground)
                .with_background(px(36.), t.primary)
                .rounded_full(),
        )
        .into_any_element()
}

fn custom(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let mark = || Icon::from_path("mark.svg");
    inline(cx)
        .gap(cx.theme().space().s16)
        .child(mark().large())
        .child(
            Button::new("custom-icon")
                .icon(mark())
                .label(tr("custom_icon"))
                .on_click(|_, w, cx| note(tr("icon_source"), w, cx)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{IconName, search};

    #[test]
    fn icon_queries_accept_rust_names_and_svg_stems() {
        for query in [
            "ArrowRight",
            "arrow-right",
            "arrow right",
            "IconName::ArrowRight",
            "arrow-right.svg",
            "icons/arrow-right.svg",
        ] {
            assert_eq!(search(query).first(), Some(&IconName::ArrowRight));
        }
        assert!(search("coffee").contains(&IconName::Coffee));
        assert!(search("xyz-nonexistent").is_empty());
        assert_eq!(search(""), IconName::ALL);
    }
}
