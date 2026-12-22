//! CPU cost of a GPUI redraw, without platform text shaping or GPU presentation.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{hint::black_box, rc::Rc, sync::Arc, time::Instant};
use treen_ui::{IconName, Sidebar, SidebarItem};

const WARMUP: usize = 120;
const FRAMES: usize = 600;
const STEPS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Text,
    Expanded,
    Collapsed,
    Transition,
    Long,
    Virtual,
}

struct Navigation {
    scene: Scene,
    collapsed: bool,
    pages: Rc<[SidebarItem]>,
}

fn page(i: usize, text_only: bool) -> SidebarItem {
    SidebarItem::new(i, format!("Page {i}"))
        .when(!text_only, |item| item.icon(IconName::Folder))
        .active(i == 3)
        .on_click(move |_, _, _| {
            black_box(i);
        })
}

impl Render for Navigation {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().flex();
        if self.scene == Scene::Virtual {
            return root.child(
                Sidebar::virtualized("nav", self.pages.clone())
                    .header("Header")
                    .footer("Footer"),
            );
        }
        let sidebar = Sidebar::new("nav")
            .header("Header")
            .footer("Footer")
            .collapsed(self.collapsed);
        root.child(match self.scene {
            Scene::Text => sidebar.w(px(240.)).items((0..20).map(|i| page(i, true))),
            Scene::Long => sidebar.items(self.pages.iter().cloned()),
            _ => sidebar.items((0..42).map(|i| page(i, false))),
        })
    }
}

fn run(scene: Scene) -> Result<()> {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    app.update(treen_theme::init);
    // Compare the same 500 prepared descriptors, including the same callbacks.
    let pages = if matches!(scene, Scene::Long | Scene::Virtual) {
        (0..500).map(|i| page(i, false)).collect()
    } else {
        Rc::from([])
    };
    let window = app.open_window(size(px(1200.), px(900.)), |_, cx| {
        cx.new(|_| Navigation {
            scene,
            collapsed: scene == Scene::Collapsed,
            pages,
        })
    })?;
    let view = app.update(|cx| window.root(cx).unwrap());
    let step = treen_theme::Motion::default().duration_panel / STEPS as u32;
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..WARMUP + FRAMES {
        if scene == Scene::Transition {
            app.advance_clock(step);
            if frame.is_multiple_of(STEPS) {
                app.update(|cx| view.update(cx, |nav, _| nav.collapsed = !nav.collapsed));
            }
        }
        let start = Instant::now();
        app.update_window(window.into(), |_, w, cx| {
            w.simulate_next_frame(cx);
            w.refresh();
            w.draw(cx).clear(cx);
        })?;
        if frame >= WARMUP {
            times.push(start.elapsed());
        }
    }
    times.sort_unstable();
    let percentile = |p| times[FRAMES * p / 100 - 1];
    println!(
        "{scene:?} ({FRAMES} frames) p50 {:?}, p95 {:?}, p99 {:?}",
        percentile(50),
        percentile(95),
        percentile(99)
    );
    Ok(())
}

fn main() -> Result<()> {
    for scene in [
        Scene::Text,
        Scene::Expanded,
        Scene::Collapsed,
        Scene::Transition,
        Scene::Long,
        Scene::Virtual,
    ] {
        run(scene)?;
    }
    Ok(())
}
