//! Button styles, sizes and interaction states.

use treen::gpui::*;
use treen::rust_i18n;
use treen::theme::ActiveTheme as _;
use treen::{Badge, Button, ButtonColors, ButtonVariant, ButtonVariants as _, IconName, LinkColor, Sizable as _};
use treen::{DropdownMenu as _, DropdownMenuItem};

use super::{Preview, Variant, inline, note, variant};
use crate::{Gallery, tr};

#[derive(Default)]
pub(crate) struct Buttons {
    pub(crate) variant: usize,
    size: usize,
    bookmarked: bool,
    pub(crate) review: Review,
}

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| Button::new("save").label(tr("save")).into_any_element(),
    |_| {
        if &*rust_i18n::locale() == "en" {
            "use treen::Button;\n\nButton::new(\"save\").label(\"Save\")"
        } else {
            "use treen::Button;\n\nButton::new(\"save\").label(\"保存\")"
        }
    },
);

// Keep each status color's default, filled and outlined versions together.
macro_rules! status {
    ($title:literal, $style:ident, $variant:ident, $label:literal) => {
        variant(
            $title,
            |_, cx| {
                inline(cx)
                    .child(Button::new("soft").$style().label($label))
                    .child(Button::new("solid").filled(ButtonVariant::$variant).label("Solid"))
                    .child(Button::new("outline").$style().outline().label("Outline"))
                    .into_any_element()
            },
            |_| {
                concat!(
                    "use treen::gpui::{ParentElement, Styled, div};\n",
                    "use treen::{Button, ButtonVariant, ButtonVariants as _};\n\n",
                    "let soft = Button::new(\"soft\").",
                    stringify!($style),
                    "().label(\"",
                    $label,
                    "\");\n",
                    "let solid = Button::new(\"solid\")\n    .filled(ButtonVariant::",
                    stringify!($variant),
                    ")\n",
                    "    .label(\"Solid\");\n",
                    "let outline = Button::new(\"outline\").",
                    stringify!($style),
                    "().outline().label(\"Outline\");\n\n",
                    "div().flex().items_center().gap_2()\n",
                    "    .child(soft).child(solid).child(outline)"
                )
            },
        )
    };
}

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.demo", hero, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div};
use treen::{Button, IconName};

div().flex().items_center().gap_3()
    .child(Button::new("send").icon(IconName::Mail).label("发送邮件"))
    .child(Button::new("bookmark").outline()
        .icon(IconName::Bookmark).tooltip("收藏"))"#
    }),
    variant("examples.variants", variants, |e| STYLES[e.buttons.variant].code),
    variant("examples.sizes", sizes, |e| SIZES[e.buttons.size].code),
    status!("examples.success", success, Success, "Success"),
    status!("examples.warning", warning, Warning, "Warning"),
    status!("examples.destructive", destructive, Destructive, "Destructive"),
    variant(
        "examples.outlined",
        |_, cx| {
            inline(cx)
                .child(Button::new("default").outline().label("Default"))
                .child(Button::new("primary").primary().outline().label("Primary"))
                .child(Button::new("secondary").secondary().outline().label("Secondary"))
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{ParentElement, Styled, div};
use treen::{Button, ButtonVariants as _};

div().flex().items_center().gap_2()
    .child(Button::new("default").outline().label("Default"))
    .child(Button::new("primary").primary().outline().label("Primary"))
    .child(Button::new("secondary").secondary().outline().label("Secondary"))"#
        },
    ),
    variant(
        "examples.links",
        |_, cx| {
            let t = cx.theme();
            let brand = t.color("brand").unwrap_or(t.primary);
            inline(cx)
                .child(Button::new("link").link().label("Link"))
                .child(Button::new("brand").link_color(LinkColor::Custom(brand)).label("Brand"))
                .child(
                    Button::new("destructive")
                        .link_color(LinkColor::Destructive)
                        .label("Destructive"),
                )
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{ParentElement, Styled, div};
use treen::theme::ActiveTheme as _;
use treen::{Button, ButtonVariants as _, LinkColor};

let t = cx.theme();
let brand = t.color("brand").unwrap_or(t.primary);
div().flex().items_center().gap_2()
    .child(Button::new("link").link().label("Link"))
    .child(Button::new("brand").link_color(LinkColor::Custom(brand)).label("Brand"))
    .child(Button::new("destructive").link_color(LinkColor::Destructive).label("Destructive"))"#
        },
    ),
    variant("examples.icons", icons, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div};
use treen::{Button, IconName};

div().flex().items_center().gap_2()
    .child(Button::new("add").icon(IconName::Plus).label("添加"))
    .child(Button::new("search").outline()
        .icon(IconName::Search).tooltip("搜索"))"#
    }),
    variant(
        "examples.image_and_text",
        |_, _| {
            Button::new("bloom")
                .outline()
                .accessibility_label("Bloom")
                .child(img("bloom.svg").size(px(16.)))
                .child("Bloom")
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{ParentElement, Styled, img, px};
use treen::Button;

Button::new("bloom")
    .outline()
    .accessibility_label("Bloom")
    .child(img("bloom.svg").size(px(16.)))
    .child("Bloom")"#
        },
    ),
    variant("examples.states", states, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div};
use treen::Button;

div().flex().items_center().gap_2()
    .child(Button::new("save").label("保存"))
    .child(Button::new("saving").label("保存中").loading(true))
    .child(Button::new("unavailable").label("保存").disabled(true))"#
    }),
    example!(
        "examples.selected",
        Button::new("selected")
            .outline()
            .selected(true)
            .icon(IconName::Check)
            .label("Selected")
    ),
    variant(
        "examples.dropdown",
        |_, _| {
            Button::new("more")
                .outline()
                .label(tr("more"))
                .dropdown_caret(true)
                .dropdown_menu(|menu, _, _| {
                    menu.item(DropdownMenuItem::new(tr("edit")).on_click(|_, w, cx| note(tr("edit"), w, cx)))
                        .item(DropdownMenuItem::new(tr("copy")).on_click(|_, w, cx| note(tr("copy"), w, cx)))
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem};

Button::new("more").outline().label("更多").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(DropdownMenuItem::new("编辑"))
            .item(DropdownMenuItem::new("复制"))
    })"#
        },
    ),
    example!(
        "examples.copy",
        div()
            .flex()
            .items_center()
            .gap_2()
            .child("cargo run -p treen-gallery -- Button")
            .child(Button::copy("copy-command", "cargo run -p treen-gallery -- Button"))
    ),
    variant(
        "examples.custom_colors",
        |_, cx| {
            let t = cx.theme();
            let brand = t.color("brand").unwrap_or(t.primary);
            Button::new("custom")
                .label("Custom")
                .colors(ButtonColors {
                    bg: brand,
                    fg: t.background,
                    hover: brand.opacity(0.85),
                    active: brand.opacity(0.7),
                    border: None,
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, ButtonColors};
use treen::theme::ActiveTheme as _;

let t = cx.theme();
let brand = t.color("brand").unwrap_or(t.primary);
Button::new("custom").label("Custom").colors(ButtonColors {
    bg: brand,
    fg: t.background,
    hover: brand.opacity(0.85),
    active: brand.opacity(0.7),
    border: None,
})"#
        },
    ),
    variant("examples.review", review, |e| match e.buttons.review {
        Review::ChangesRequested => {
            r#"use treen::{Button, ButtonVariants as _, IconName};

Button::new("fix").warning().icon(IconName::Undo2).label("退回修改")"#
        }
        _ => {
            r#"use treen::{Button, ButtonVariants as _, IconName};

Button::new("pass").success().icon(IconName::Check).label("通过审核")"#
        }
    }),
];

fn hero(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let bookmarked = preview.examples.buttons.bookmarked;
    inline(cx)
        .gap(cx.theme().space().s12)
        .child(
            Button::new("send")
                .icon(IconName::Mail)
                .label(tr("send_mail"))
                .on_click(|_, w, cx| note(tr("clicked"), w, cx)),
        )
        .child(
            Button::new("bookmark")
                .outline()
                .selected(bookmarked)
                .icon(if bookmarked {
                    IconName::BookmarkCheck
                } else {
                    IconName::Bookmark
                })
                .tooltip(tr("bookmark"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.examples.buttons.bookmarked = !this.examples.buttons.bookmarked;
                    cx.notify();
                })),
        )
        .into_any_element()
}

struct Sample {
    build: fn() -> Button,
    code: &'static str,
}

// Keep the copyable Rust expression and the rendered button in sync.
macro_rules! sample {
    ($button:expr $(, $extension:ident)?) => {
        Sample {
            build: || $button,
            code: concat!("use treen::Button;\n", $("use treen::", stringify!($extension), " as _;\n",)? "\n", stringify!($button)),
        }
    };
}

const STYLES: &[Sample] = &[
    sample!(Button::new("default").label("Default")),
    sample!(Button::new("outline").outline().label("Outline")),
    sample!(Button::new("secondary").secondary().label("Secondary"), ButtonVariants),
    sample!(Button::new("ghost").ghost().label("Ghost"), ButtonVariants),
    sample!(Button::new("success").success().label("Success"), ButtonVariants),
    sample!(Button::new("warning").warning().label("Warning"), ButtonVariants),
    sample!(Button::new("remove").destructive().label("Destructive"), ButtonVariants),
    sample!(Button::new("link").link().label("Link"), ButtonVariants),
];

const SIZES: &[Sample] = &[
    sample!(Button::new("xs").outline().xsmall().label("Extra Small"), Sizable),
    sample!(Button::new("sm").outline().small().label("Small"), Sizable),
    sample!(Button::new("md").outline().label("Default")),
    sample!(Button::new("lg").outline().large().label("Large"), Sizable),
    sample!(Button::new("compact").outline().compact().label("Compact")),
];

fn variants(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    samples(STYLES, |buttons, i| buttons.variant = i, cx)
}

fn sizes(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    samples(SIZES, |buttons, i| buttons.size = i, cx)
}

fn samples(items: &[Sample], select: fn(&mut Buttons, usize), cx: &mut Context<Gallery>) -> AnyElement {
    inline(cx)
        .flex_wrap()
        .children(items.iter().enumerate().map(|(i, sample)| {
            (sample.build)().on_click(cx.listener(move |this, _, _, cx| {
                select(&mut this.examples.buttons, i);
                cx.notify();
            }))
        }))
        .into_any_element()
}

fn icons(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    inline(cx)
        .child(
            Button::new("add")
                .icon(IconName::Plus)
                .label(tr("add"))
                .on_click(|_, w, cx| note(tr("add"), w, cx)),
        )
        .child(
            Button::new("search-action")
                .outline()
                .icon(IconName::Search)
                .tooltip(tr("search_label"))
                .on_click(|_, w, cx| note(tr("search_label"), w, cx)),
        )
        .into_any_element()
}

fn states(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    inline(cx)
        .child(
            Button::new("save")
                .label(tr("save"))
                .on_click(|_, w, cx| note(tr("saved"), w, cx)),
        )
        .child(Button::new("saving").label(tr("saving")).loading(true))
        .child(Button::new("unavailable").label(tr("save")).disabled(true))
        .into_any_element()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Review {
    #[default]
    Pending,
    Approved,
    ChangesRequested,
}

fn review(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let space = cx.theme().space();
    let status = preview.examples.buttons.review;
    let badge = match status {
        Review::Pending => Badge::secondary().label(tr("awaiting_review")),
        Review::Approved => Badge::success().label(tr("approved")),
        Review::ChangesRequested => Badge::warning().label(tr("changes_requested")),
    };
    let choose = |next| {
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.examples.buttons.review = next;
            cx.notify();
        })
    };
    inline(cx)
        .flex_wrap()
        .child(div().font_weight(FontWeight::MEDIUM).child(tr("report")))
        .child(badge)
        .child(div().mx(space.s8).h(space.s16).w(px(1.)).bg(cx.theme().border))
        .child(
            Button::new("pass")
                .success()
                .icon(IconName::Check)
                .label(tr("approve"))
                .on_click(choose(Review::Approved)),
        )
        .child(
            Button::new("fix")
                .warning()
                .icon(IconName::Undo2)
                .label(tr("request_changes"))
                .on_click(choose(Review::ChangesRequested)),
        )
        .child(
            Button::new("reset-review")
                .ghost()
                .small()
                .icon(IconName::RotateCcw)
                .tooltip(tr("reset_review"))
                .disabled(status == Review::Pending)
                .on_click(choose(Review::Pending)),
        )
        .into_any_element()
}
