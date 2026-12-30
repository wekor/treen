use std::time::Duration;
use treen::table::{self, Column, DataTable};
use treen::{InputEvent, InputState, Pagination, gpui::Task, prelude::*, search_input};

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Size,
}

struct File {
    id: usize,
    name: String,
    mb: usize,
}

const PAGE_SIZE: usize = 4;

pub struct Files {
    search: Entity<InputState>,
    rows: Entity<DataTable<File, Sort>>,
    sort: Option<(Sort, bool)>,
    page: usize,
    pages: usize,
    request: Option<Task<()>>,
}

impl Files {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索文件名，例如 03"));
        let columns = vec![
            Column::new("文件名", px(180.), |file: &File, _| {
                file.name.clone().into_any_element()
            })
            .sortable_by(Sort::Name),
            Column::new("大小", px(100.), |file: &File, _| {
                format!("{} MB", file.mb).into_any_element()
            })
            .right()
            .sortable_by(Sort::Size),
        ];
        let rows = table::new_with_ids(columns, ("没有匹配的文件", Some("试试其他关键词".into())), cx);
        table::set_row_id(&rows, |file| file.id.into(), cx);
        table::set_density(&rows, table::RowDensity::Compact, cx);
        table::set_viewport(&rows, table::ViewportMode::Paged, cx);
        table::on_sort(&rows, cx, |view: &mut Self, key, cx| {
            view.sort = table::next_sort(view.sort, key);
            table::set_sort(&view.rows, view.sort, cx);
            view.load(1, cx);
        });
        cx.subscribe(&search, |view, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                view.load(1, cx);
            }
        })
        .detach();
        let mut view = Self {
            search,
            rows,
            sort: None,
            page: 1,
            pages: 0,
            request: None,
        };
        view.load(1, cx);
        view
    }

    fn load(&mut self, page: usize, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let sort = self.sort;
        table::set_loading(&self.rows, true, cx);
        // Replacing the task cancels the previous request, including slower searches.
        self.request = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let mut files: Vec<_> = (1..=17)
                .map(|id| File {
                    id,
                    name: format!("clip-{id:02}.mp4"),
                    mb: 10 + id * 37 % 100,
                })
                .filter(|file| file.name.contains(&query))
                .collect();
            if let Some((key, descending)) = sort {
                files.sort_by(|a, b| {
                    let order = match key {
                        Sort::Name => a.name.cmp(&b.name),
                        Sort::Size => a.mb.cmp(&b.mb),
                    };
                    if descending { order.reverse() } else { order }
                });
            }
            let pages = files.len().div_ceil(PAGE_SIZE);
            let page = page.clamp(1, pages.max(1));
            let rows = files.into_iter().skip((page - 1) * PAGE_SIZE).take(PAGE_SIZE).collect();
            view.update(cx, |view, cx| {
                view.pages = pages;
                view.page = page;
                table::set_page_rows(&view.rows, page, rows, cx);
                table::set_loading(&view.rows, false, cx);
                cx.notify();
            })
            .ok();
        }));
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(search_input(&self.search, cx).cleanable(true))
            .child(div().flex_1().min_h_0().child(table::view(&self.rows)))
            .children((self.pages > 1).then(|| {
                Pagination::new("pages")
                    .current_page(self.page)
                    .total_pages(self.pages)
                    .on_page_change(cx.listener(|view, &page, _, cx| view.load(page, cx)))
            }))
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Files::new))
            .detach_and_log_err(cx);
    });
}
