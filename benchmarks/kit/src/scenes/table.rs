use gpui::*;
use gpui_kit::component::{
    Sizable as _,
    table::{Column, DataTable, TableDelegate, TableState},
};
use harness::{After, Host, Scene, TABLE_COLUMN_WIDTH, TABLE_COLUMNS, TABLE_ROWS};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let state = cx.new(|cx| TableState::new(Cells, window, cx));
    Box::new(Table { state })
}

struct Cells;

impl TableDelegate for Cells {
    fn columns_count(&self, _: &App) -> usize {
        TABLE_COLUMNS
    }

    fn rows_count(&self, _: &App) -> usize {
        TABLE_ROWS
    }

    fn column(&self, c: usize, _: &App) -> Column {
        Column::new(format!("c{c}"), format!("C{c}")).width(px(TABLE_COLUMN_WIDTH))
    }

    fn render_td(&mut self, r: usize, c: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        format!("R{r}C{c}")
    }
}

struct Table {
    state: Entity<TableState<Cells>>,
}

impl Scene for Table {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        // Treen's compact rows and header: 36 px rows under a 40 px header, so both show the same rows.
        // A custom pixel size sets no text size, so match Treen's small cell text.
        let table = DataTable::new(&self.state)
            .with_size(px(36.))
            .header_row_height(px(40.));
        div().size_full().text_sm().child(table).into_any_element()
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
