use gpui::*;
use harness::memory::{self, CountingAllocator};
use treen_ui::Typography;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(std::alloc::System);

fn main() -> Result<()> {
    memory::typography(
        "treen",
        |_| {},
        |page, window, cx| treen_ui::init(move |_, _| page)(window, cx),
        |id, text, selectable| {
            Typography::body(text!(id = id, text))
                .selectable(selectable)
                .into_any_element()
        },
        |id, text, selectable| {
            Typography::code(text!(id = id, text))
                .selectable(selectable)
                .into_any_element()
        },
    )
}
