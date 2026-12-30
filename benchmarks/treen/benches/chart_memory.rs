#[path = "chart/board.rs"]
mod board;
#[path = "../src/scenes/chart.rs"]
mod chart;

use gpui::*;
use harness::{
    Host, Scene,
    memory::{self, CountingAllocator},
};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(std::alloc::System);

impl Scene for board::Scene {
    fn render(&mut self, frame: usize, _: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        board::bars(*self, frame, cx).into_any_element()
    }
}

fn main() -> Result<()> {
    memory::charts("treen", treen_theme::init, chart::new)?;
    for scene in board::SCENES {
        memory::measure(&format!("treen/{scene:?}"), treen_theme::init, Box::new(scene))?;
    }
    Ok(())
}
