pub mod example;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;
use treen::theme::ActiveTheme as _;

use treen::gpui::*;
use treen::table::{self, Column, DataTable};

use super::lists::{COUNT, PAGE_ROWS, status};
use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

#[derive(Default)]
pub(super) struct Tables {
    views: [OnceCell<Entity<DataTable<usize>>>; 2],
    page: usize,
}

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| sample_table(false, true),
    |_| {
        r#"use treen::table::{Table, TableBody, TableCell, row};

Table::new().child(TableBody::new().child(
    row().child(TableCell::new().child("DV-01"))
))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    standalone(
        "examples.complete_table",
        |p, cx| {
            if p.compact {
                render(p, cx)
            } else {
                super::demo(&p.examples.table_example, example::Files::new)
            }
        },
        |_| include_str!("example.rs"),
    ),
    variant("examples.fixed_header_many_rows", render, |_| {
        r#"use treen::table::{self, Column};

let device = Column::new("设备", px(144.), |i: &usize, _| {
    format!("DV-{:06}", i + 1).into_any_element()
});
let columns = vec![device];
let rows = table::new(columns, ("暂无文件", None), cx);
table::set_viewport(&rows, table::ViewportMode::Fit, cx);
table::set_row_id(&rows, |&id| id.into(), cx);
table::set_rows(&rows, (0..100_000).collect(), cx);
table::view(&rows)"#
    }),
    variant("examples.paged_pinned_columns", render, |_| {
        r#"use treen::table::{self, Column};

let device = Column::new("设备", px(144.), |i: &usize, _| {
    format!("DV-{:06}", i + 1).into_any_element()
});
let size = Column::new("大小", px(108.), |i: &usize, _| {
    format!("{} MB", 50 + i).into_any_element()
}).pinned();
let columns = vec![device, size];
let rows = table::new(columns, ("暂无文件", None), cx);
table::set_viewport(&rows, table::ViewportMode::Paged, cx);
table::set_row_id(&rows, |&id| id.into(), cx);
table::set_page_rows(&rows, 1, (0..20).collect(), cx);
table::view(&rows)"#
    }),
    variant("examples.default", render, |_| {
        r#"table::Table::new().child(table::TableBody::new().child(
    table::row()
        .child(table::TableCell::new().child("DV-01"))
        .child(table::TableCell::new().child("24 MB"))
))"#
    }),
    variant("examples.with_status", render, |_| {
        r#"table::Table::new().child(table::TableBody::new().child(
    table::row()
        .child(table::TableCell::new().child("DV-01"))
        .child(table::TableCell::new().child(Badge::success().label("已完成")))
))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact;
    let i = preview.index.saturating_sub(1);
    if compact || i >= 2 {
        sample_table(i == 3, compact)
    } else {
        preview.examples.tables.table(i, cx)
    }
}

fn sample_table(with_status: bool, compact: bool) -> AnyElement {
    let head = |value| table::TableHead::new().flex_1().child(value);
    let cell = |value| table::TableCell::new().flex_1().child(value);
    table::Table::new()
        .w_full()
        .max_w(px(460.))
        .child(
            table::header().child(table::row().child(head(tr("device"))).child(head(tr(if with_status {
                "status"
            } else {
                "size"
            })))),
        )
        .child(
            table::TableBody::new().children(
                ["DV-01", "DV-02"]
                    .into_iter()
                    .enumerate()
                    .take(if compact { 1 } else { 2 })
                    .map(|(i, id)| {
                        let value = if with_status {
                            status(i).into_any_element()
                        } else {
                            ["24 MB", "16 MB"][i].into_any_element()
                        };
                        table::row().child(cell(id.into_any_element())).child(cell(value))
                    }),
            ),
        )
        .into_any_element()
}

impl Tables {
    fn table(&self, index: usize, cx: &mut Context<Gallery>) -> AnyElement {
        let rows = self.views[index].get_or_init(|| make_table(index == 1, cx));
        if index == 0 {
            return table::view(rows);
        }
        let table = rows.downgrade();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(cx.theme().space().s8)
            .child(div().flex_1().min_h_0().child(table::view(rows)))
            .child(
                div().flex().justify_end().child(
                    treen::Pagination::new("sample-pages")
                        .current_page(self.page + 1)
                        .total_pages(8)
                        .on_page_change(cx.listener(move |gallery, page: &usize, _, cx| {
                            if let Some(table) = table.upgrade() {
                                gallery.examples.tables.page = *page - 1;
                                load_page(&table, *page, cx);
                                cx.notify();
                            }
                        })),
                ),
            )
            .into_any_element()
    }
}

fn load_page(table: &Entity<DataTable<usize>>, page: usize, cx: &mut App) {
    let start = (page - 1) * PAGE_ROWS;
    table::set_page_rows(table, page, (start..start + PAGE_ROWS).collect(), cx);
}

fn make_table(paged: bool, cx: &mut Context<Gallery>) -> Entity<DataTable<usize>> {
    // Keep the file count in view and leave room to scroll to the size column.
    let (files_width, size_width) = if paged { (108., 288.) } else { (132., 132.) };
    let columns = vec![
        Column::new(tr("device"), px(144.), |i: &usize, _| {
            format!("DV-{:06}", i + 1).into_any_element()
        }),
        Column::new(tr("batch"), px(132.), |i: &usize, _| {
            format!("B-{:04}", i / 30 + 1).into_any_element()
        }),
        Column::new(tr("files"), px(files_width), |i: &usize, _| {
            (i % 12 + 1).to_string().into_any_element()
        })
        .right(),
        Column::new(tr("size"), px(size_width), |i: &usize, _| {
            format!("{} MB", 50 + i % 800).into_any_element()
        })
        .right(),
        Column::new(tr("status"), px(108.), |i, _| status(*i).into_any_element())
            .pinned()
            .center(),
    ];
    let rows = table::new(columns, (tr("empty"), None), cx);
    table::set_row_id(&rows, |&id| id.into(), cx);
    if paged {
        table::set_viewport(&rows, table::ViewportMode::Paged, cx);
        load_page(&rows, 1, cx);
    } else {
        table::set_viewport(&rows, table::ViewportMode::Fit, cx);
        table::set_rows(&rows, (0..COUNT).collect(), cx);
    }
    let selected = Rc::new(Cell::new(None));
    let current = selected.clone();
    table::set_selection_predicate(&rows, move |i, _| current.get() == Some(*i), cx);
    let weak = rows.downgrade();
    table::on_row_click(&rows, cx, move |_, item, _, cx| {
        selected.set(Some(*item));
        weak.update(cx, |_, cx| cx.notify()).ok();
    });
    rows
}
