use gpui::*;
use harness::tabs::{Benchmark, Row, Style};
use treen_ui::{Tab, TabBar, TabVariant};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

fn build(row: Row, _: &App) -> AnyElement {
    let variant = match row.style() {
        Style::Segmented => TabVariant::Segmented,
        Style::Underline => TabVariant::Underline,
        Style::Pill => TabVariant::Pill,
        Style::Outline => TabVariant::Outline,
        Style::Plain => TabVariant::Plain,
        Style::Folder => TabVariant::Folder,
    };
    let bar = TabBar::new("tabs").with_variant(variant).selected_index(row.selected());
    let bar = if row.text_only() {
        bar.children(row.items().map(|(label, _)| label))
    } else {
        bar.children(row.items().map(|(label, count)| Tab::new().label(label).count(count)))
    };
    bar.on_select(row.on_select()).into_any_element()
}

fn main() -> Result<()> {
    Benchmark {
        library: "treen",
        init: |_| {},
        build,
    }
    .run((), |page, window, cx| treen_ui::init(move |_, _| page)(window, cx))
}
