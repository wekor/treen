use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::{
    ActiveTheme as _,
    tab::{Tab, TabBar, TabVariant},
};
use harness::tabs::{Benchmark, Row, Style};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

fn build(row: Row, cx: &App) -> AnyElement {
    let variant = match row.style() {
        Style::Segmented => TabVariant::Segmented,
        Style::Underline => TabVariant::Underline,
        Style::Pill => TabVariant::Pill,
        Style::Outline => TabVariant::Outline,
        Style::Plain => TabVariant::Tab,
        Style::Folder => TabVariant::Folder,
    };
    let bar = TabBar::new("tabs").with_variant(variant).selected_index(row.selected());
    let bar = if row.text_only() {
        bar.children(row.items().map(|(label, _)| label))
    } else {
        let muted = cx.theme().muted_foreground;
        bar.children(row.items().map(|(label, count)| {
            // Kit exposes a trailing slot for the count.
            Tab::new().label(label).when_some(count, |tab, count| {
                tab.suffix(div().text_xs().text_color(muted).child(count.to_string()))
            })
        }))
    };
    bar.on_click(row.on_select()).into_any_element()
}

fn main() -> Result<()> {
    Benchmark {
        library: "kit",
        init: gpui_kit::init,
        build,
    }
    .run(gpui_kit::assets::Assets, |page, window, cx| {
        let view = cx.new(|_| page);
        cx.new(|cx| gpui_kit::base::Root::new(view, window, cx))
    })
}
