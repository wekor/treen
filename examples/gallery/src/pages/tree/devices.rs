use treen::gpui::{AppContext as _, Context, SharedString};
use treen::tree::{TreeItem, TreeModel, TreeState};

pub fn device_tree(label: SharedString, cx: &mut Context<TreeState>) -> TreeState {
    let model = cx.background_spawn(async move {
        let devices = (1..=10_000).map(|i| {
            let id: SharedString = format!("DV-{i:05}").into();
            TreeItem::new(id.clone(), id)
        });
        let root = TreeItem::new("devices", label).expanded(true).children(devices);
        TreeModel::new(vec![root])
    });
    cx.spawn(async move |tree, cx| {
        let model = model.await;
        let _ = tree.update(cx, |state, cx| state.set_model(model, cx));
    })
    .detach();
    TreeState::new(cx)
}
