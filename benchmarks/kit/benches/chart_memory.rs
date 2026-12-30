#[path = "../src/scenes/chart.rs"]
mod chart;

use harness::memory::CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(std::alloc::System);

fn main() -> gpui::Result<()> {
    harness::memory::charts("kit", gpui_kit::component::theme::init, chart::new)
}
