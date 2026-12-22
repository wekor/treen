use gpui::*;
use gpui_kit::component::{
    list::ListItem,
    tree::{self, TreeItem, TreeState},
};
use harness::{After, Host, Scene, TREE_FOLDERS, TREE_LEAVES};

pub fn new(_window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let folders: Vec<_> = (0..TREE_FOLDERS)
        .map(|f| {
            TreeItem::new(format!("{f}"), format!("Folder {f}"))
                .expanded(true)
                .children((0..TREE_LEAVES).map(|i| TreeItem::new(format!("{f}.{i}"), format!("Item {f}.{i}"))))
        })
        .collect();
    let state = cx.new(|cx| TreeState::new(cx).items(folders));
    Box::new(Tree { state })
}

struct Tree {
    state: Entity<TreeState>,
}

impl Scene for Tree {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let rows = tree::tree(&self.state, |ix, entry, _, _, _| {
            ListItem::new(ix)
                .pl(px(16. * entry.depth() as f32))
                .child(entry.item().label.clone())
        });
        div().size_full().child(rows).into_any_element()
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
