pub mod example;

use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{Button, Resizable, ResizableGroup, ResizablePanel, Sizable as _};

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        Resizable::new(
            "files",
            div().p_2().child(tr("files")),
            div().p_2().child(tr("details")),
        )
        .position(p.examples.usage_split)
        .limits(px(100.)..=px(320.))
        .min_secondary(px(100.))
        .on_resize(cx.listener(|this, &size, _, cx| {
            this.examples.usage_split = size;
            cx.notify();
        }))
        .into_any_element()
    },
    |_| {
        r#"treen::Resizable::new("files", "Files", "Details")
    .position(self.width)
    .min_secondary(px(100.))
    .limits(px(100.)..=px(320.))
    .on_resize(cx.listener(|this, &size, _, cx| {
        this.width = size;
        cx.notify();
    }))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.side_by_side", render, |_| {
        r#"treen::Resizable::new("panes", files, details)
    .position(self.width)
    .limits(px(80.)..=px(360.))
    .min_secondary(px(80.))
    .on_resize(cx.listener(|this, &width, _, cx| {
        this.width = width;
        cx.notify();
    }))"#
    }),
    variant("examples.stacked", render, |_| {
        r#"treen::Resizable::new("rows", files, details)
    .axis(Axis::Vertical)
    .position(self.height)
    .limits(px(36.)..=px(120.))
    .min_secondary(px(36.))
    .on_resize(cx.listener(|this, &height, _, cx| {
        this.height = height;
        cx.notify();
    }))"#
    }),
    variant("examples.panel_group", group, |_| {
        r#"use treen::{Icon, IconName, ResizableGroup, ResizablePanel};

ResizableGroup::new("workspace")
    .panel(ResizablePanel::new("rail", Icon::new(IconName::PanelLeft)).fixed(px(40.)))
    .panel(ResizablePanel::new("files", "Files").weight(self.weights[1]))
    .panel(ResizablePanel::new("editor", "Details").weight(self.weights[2]))
    .panel(ResizablePanel::new("preview", "Preview")
        .visible(self.show_preview).weight(self.weights[3]))
    .on_resize(cx.listener(|this, values: &[f32], _, cx| {
        this.weights.copy_from_slice(values);
        cx.notify();
    }))"#
    }),
    standalone(
        "examples.reader",
        |p, _| super::demo(&p.examples.reading_example, example::Reader::new),
        |_| include_str!("example.rs"),
    ),
];

fn render(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = p.index;
    let pane = |key, color| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(color)
            .child(tr(key))
    };
    let t = cx.theme();
    let split = Resizable::new(p.id, pane("files", t.muted), pane("details", t.background))
        .rounded(cx.theme().radius().md)
        .border_1()
        .border_color(t.border);
    let split = match i {
        0 => split.limits(px(80.)..=px(360.)).min_secondary(px(80.)),
        _ => split
            .axis(Axis::Vertical)
            .limits(px(36.)..=px(120.))
            .min_secondary(px(36.)),
    };
    if p.compact {
        return split.position(px(96.)).h(px(72.)).into_any_element();
    }
    split
        .position(p.examples.split[i])
        .on_resize(cx.listener(move |this, &size, _, cx| {
            this.examples.split[i] = size;
            cx.notify();
        }))
        .into_any_element()
}

fn group(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let t = cx.theme();
    let weights = p.examples.pane_weights;
    let pane = |i: usize, key: &'static str| {
        let title = tr(key);
        let body = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .bg(if i == 2 { t.background } else { t.muted })
            .child(title.clone());
        ResizablePanel::new(key, body)
            .accessibility_label(title)
            .limits(px(52.)..=Pixels::MAX)
            .weight(weights[i])
    };
    let group = ResizableGroup::new(p.id)
        .panel(
            ResizablePanel::new(
                "rail",
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(treen::Icon::new(treen::IconName::PanelLeft)),
            )
            .fixed(px(40.)),
        )
        .panel(pane(1, "files"))
        .panel(pane(2, "details"))
        .panel(pane(3, "preview").visible(!p.examples.hide_preview))
        .border_1()
        .border_color(t.border)
        .rounded(cx.theme().radius().md)
        .on_resize(cx.listener(|this, values: &[f32], _, cx| {
            this.examples.pane_weights.copy_from_slice(values);
            cx.notify();
        }));
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .items_start()
        .child(
            Button::new("visible")
                .small()
                .label(tr("toggle_preview"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.examples.hide_preview = !this.examples.hide_preview;
                    cx.notify();
                })),
        )
        .child(div().w_full().flex_1().min_h_0().child(group))
        .into_any_element()
}
