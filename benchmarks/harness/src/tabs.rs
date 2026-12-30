//! One process per case. GPUI shares the platform text system across headless contexts.

mod measure;

use crate::{TABS, TabWorkload};
use gpui::*;
use std::{cell::Cell, rc::Rc};

const LABELS: [&str; 4] = ["全部", "审核中", "合作中", "已终止"];
const COUNTS: [usize; 4] = [107, 783, 95, 12];

#[derive(Clone, Copy)]
pub enum Style {
    Segmented,
    Underline,
    Pill,
    Outline,
    Plain,
    Folder,
}

#[derive(Clone, Copy)]
enum Case {
    Toolbar(Style),
    Text,
    Wide(TabWorkload),
    Click,
    Keyboard,
}

const CASES: &[(&str, Case)] = &[
    ("segmented", Case::Toolbar(Style::Segmented)),
    ("underline", Case::Toolbar(Style::Underline)),
    ("pill", Case::Toolbar(Style::Pill)),
    ("outline", Case::Toolbar(Style::Outline)),
    ("plain", Case::Toolbar(Style::Plain)),
    ("folder", Case::Toolbar(Style::Folder)),
    ("text4", Case::Text),
    ("text30", Case::Wide(TabWorkload::Plain)),
    ("count30", Case::Wide(TabWorkload::Count)),
    ("update30", Case::Wide(TabWorkload::Updating)),
    ("click4", Case::Click),
    ("keyboard4", Case::Keyboard),
];

/// The adapters use their own tab builders and share all input data and page layout.
pub struct Row {
    case: Case,
    frame: usize,
    active: Rc<Cell<usize>>,
}

impl Row {
    pub fn style(&self) -> Style {
        match self.case {
            Case::Toolbar(style) => style,
            _ => Style::Segmented,
        }
    }

    pub fn selected(&self) -> usize {
        match self.case {
            Case::Wide(work) => work.selected(self.frame),
            Case::Click | Case::Keyboard => self.active.get(),
            _ => self.frame / 24 % LABELS.len(),
        }
    }

    pub fn text_only(&self) -> bool {
        matches!(self.case, Case::Text | Case::Wide(TabWorkload::Plain))
    }

    pub fn items(&self) -> impl Iterator<Item = (SharedString, Option<usize>)> {
        let len = if matches!(self.case, Case::Wide(_)) {
            TABS
        } else {
            LABELS.len()
        };
        (0..len).map(|i| match self.case {
            Case::Wide(work) => (format!("Tab {i}").into(), work.count(i, self.frame)),
            _ => (LABELS[i].into(), (!self.text_only()).then_some(COUNTS[i])),
        })
    }

    pub fn on_select(self) -> impl Fn(&usize, &mut Window, &mut App) {
        move |&selected, _, _| self.active.set(selected)
    }
}

pub struct Page {
    case: Case,
    frame: Rc<Cell<Option<usize>>>,
    active: Rc<Cell<usize>>,
    build: fn(Row, &App) -> AnyElement,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(16.))
            .font_family(".SystemUIFont")
            .text_size(px(14.))
            .line_height(relative(1.4));
        let Some(frame) = self.frame.get() else { return page };
        let row = Row {
            case: self.case,
            frame,
            active: self.active.clone(),
        };
        let strip = (self.build)(row, cx);
        let toolbar = div()
            .flex()
            .w_full()
            .flex_none()
            .items_center()
            .flex_wrap()
            .gap(px(12.))
            .child(strip);
        if matches!(self.case, Case::Wide(_)) {
            return page.child(toolbar);
        }
        let field = |width, label: &'static str| {
            div()
                .flex()
                .items_center()
                .w(px(width))
                .h(px(32.))
                .pl(px(10.))
                .rounded(px(7.))
                .border_1()
                .child(label)
        };
        page.child(
            toolbar.child(
                div()
                    .ml_auto()
                    .flex()
                    .gap(px(12.))
                    .child(field(160., "全部项目"))
                    .child(field(210., "搜索")),
            ),
        )
    }
}

pub struct Benchmark {
    pub library: &'static str,
    pub init: fn(&mut App),
    pub build: fn(Row, &App) -> AnyElement,
}

impl Benchmark {
    pub fn run<V: Render + 'static>(
        self,
        assets: impl AssetSource,
        root: impl FnOnce(Page, &mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Result<()> {
        let mut args = std::env::args().skip(1).filter(|s| s != "--bench");
        let name = args.next().unwrap_or_else(|| "segmented".into());
        if name == "--list" {
            for (name, _) in CASES {
                println!("{name}");
            }
            return Ok(());
        }
        let &(_, case) = CASES.iter().find(|(key, _)| *key == name).expect("unknown Tab case");
        let mode = args.next().unwrap_or_else(|| "aligned".into());
        assert!(args.next().is_none(), "expected <case> [aligned|cold|native]");
        let page = Page {
            case,
            frame: Rc::new(Cell::new(None)),
            active: Rc::new(Cell::new(0)),
            build: self.build,
        };
        let width = if matches!(case, Case::Wide(_)) { 4000. } else { 992. };
        match mode.as_str() {
            "aligned" | "cold" => self.headless(assets, root, page, width, mode == "aligned"),
            #[cfg(not(feature = "memory"))]
            "native" => {
                self.native(assets, root, page, width);
                Ok(())
            }
            _ => panic!("unsupported Tab benchmark mode {mode}"),
        }
    }
}
