//! A reader with a resizable settings pane and a live preview.

use treen::{Accordion, AccordionItem, Collapsible, Resizable, Slider, gpui::Pixels, prelude::*};

pub struct Reader {
    width: Pixels,
    section: Option<SharedString>,
    font_size: f64,
    show_notes: bool,
}

impl Reader {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self {
            width: px(200.),
            section: Some("type".into()),
            font_size: 18.,
            show_notes: true,
        }
    }
}

impl Render for Reader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (panel, size, help, hint, notes, sample) = if &*treen::rust_i18n::locale() == "zh-CN" {
            (
                "阅读设置",
                "字号",
                "快捷键",
                "用方向键调整字号。",
                "阅读预览",
                "风吹过湖面，水波一直荡到岸边。",
            )
        } else {
            (
                "Reading settings",
                "Type size",
                "Shortcuts",
                "Adjust the size with arrow keys.",
                "Reading preview",
                "A breeze swept across the lake.",
            )
        };
        let slider = Slider::new("size")
            .accessibility_label(size)
            .range(12.0..=32.)
            .value(self.font_size)
            .on_change(cx.listener(|this, &value, _, cx| {
                this.font_size = value;
                cx.notify();
            }));
        let settings = Accordion::new("settings")
            .item(
                AccordionItem::new("type", format!("{size} · {} px", self.font_size))
                    .open(self.section.as_deref() == Some("type"))
                    .child(slider),
            )
            .item(
                AccordionItem::new("help", help)
                    .open(self.section.as_deref() == Some("help"))
                    .child(hint),
            )
            .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
                this.section = keys.first().cloned();
                cx.notify();
            }));
        let preview = Collapsible::new("preview", notes)
            .open(self.show_notes)
            .on_open_change(cx.listener(|this, &open, _, cx| {
                this.show_notes = open;
                cx.notify();
            }))
            .child(
                div()
                    .p(cx.theme().space().sm)
                    .text_size(px(self.font_size as f32))
                    .line_height(relative(1.4))
                    .child(sample),
            );
        Resizable::new(
            "reader",
            div()
                .size_full()
                .bg(cx.theme().sidebar)
                .p(cx.theme().space().sm)
                .child(settings),
            div()
                .id("page")
                .size_full()
                .p(cx.theme().space().sm)
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(preview),
        )
        .accessibility_label(panel)
        .position(self.width)
        .limits(px(156.)..=px(320.))
        .min_secondary(px(180.))
        .on_resize(cx.listener(|this, &width, _, cx| {
            this.width = width;
            cx.notify();
        }))
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Reader::new))
            .detach_and_log_err(cx);
    });
}
