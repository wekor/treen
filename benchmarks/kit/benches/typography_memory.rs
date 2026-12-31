use gpui::*;
use gpui_kit::component::label::Label;
use harness::memory::{self, CountingAllocator};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(std::alloc::System);

fn label(id: usize, text: SharedString, selectable: bool) -> Label {
    Label::new(text)
        .id(id)
        .line_height(relative(1.618))
        .selectable(selectable)
}

fn main() -> Result<()> {
    memory::typography(
        "kit",
        gpui_kit::init,
        |page, window, cx| {
            let view = cx.new(|_| page);
            cx.new(|cx| gpui_kit::base::Root::new(view, window, cx))
        },
        |id, text, selectable| label(id, text, selectable).into_any_element(),
        |id, text, selectable| {
            label(id, text, selectable)
                .font_family(if cfg!(target_os = "windows") {
                    "Consolas"
                } else {
                    "Menlo"
                })
                .bg(rgb(0xf5f5f5))
                .px(px(4.))
                .rounded(px(6.))
                .into_any_element()
        },
    )
}
