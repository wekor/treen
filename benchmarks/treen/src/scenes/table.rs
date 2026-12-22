use gpui::*;
use harness::{After, Host, Scene, TABLE_COLUMN_WIDTH, TABLE_COLUMNS, TABLE_ROWS};
use treen_ui::table::{self, Column, DataTable};

pub fn new(_window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    // `fixed` keeps each column at its width instead of sharing out the page's spare room.
    let columns = (0..TABLE_COLUMNS)
        .map(|c| {
            Column::new(format!("C{c}"), TABLE_COLUMN_WIDTH, move |r: &usize, _| {
                format!("R{r}C{c}").into_any_element()
            })
            .fixed()
        })
        .collect();
    let rows = table::new(columns, ("No rows", None), cx);
    table::set_fit(&rows, cx);
    // 36 px rows, the compact preset; Kit's table is given the same height.
    table::set_compact(&rows, cx);
    table::set_rows(&rows, (0..TABLE_ROWS).collect(), cx);
    Box::new(Table { rows })
}

struct Table {
    rows: Entity<DataTable<usize>>,
}

impl Scene for Table {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div().size_full().child(table::view(&self.rows)).into_any_element()
    }

    fn setup(&mut self, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::hover(harness::content_center())
    }

    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::scroll()
    }

    fn redraw(&self) -> bool {
        false
    }
}
