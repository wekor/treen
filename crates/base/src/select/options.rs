//! Virtualized option semantics and pointer interaction.

use super::{SelectState, SelectableItem};
use gpui::*;

/// A visible option. Style the supplied root and add the caller's content.
pub struct OptionRow<'a, T> {
    /// The interactive list box option, with its accessible name and state.
    pub root: Stateful<Div>,
    /// Original item, before filtering.
    pub item: &'a T,
    /// The same text used for accessibility and the default visual label.
    pub label: SharedString,
    /// Whether the value is selected.
    pub selected: bool,
    /// Whether the pointer or keyboard currently targets this option.
    pub highlighted: bool,
}

/// Bind the visible options to the persistent list. Events from a previous
/// query or data revision cannot target replacement items at the same index.
pub fn options<T: SelectableItem>(
    state: &Entity<SelectState<T>>,
    cx: &App,
    draw: impl Fn(OptionRow<'_, T>, &App) -> AnyElement + 'static,
) -> Stateful<Div> {
    let s = state.read(cx);
    let state = state.clone();
    // A replacement row cannot inherit a pending press from the preceding revision.
    let revision = s.revision;
    let rows = s
        .list
        .render("select-items", s.filtered_indices.len(), move |row, _, cx| {
            let s = state.read(cx);
            let Some(&ix) = s.filtered_indices.get(row) else {
                return div().into_any_element();
            };
            let item = &s.items[ix];
            let label = item.label();
            let selected = s.selected_indices.binary_search(&ix).is_ok();
            let highlighted = s.highlighted_index == Some(ix);
            let (move_state, click_state) = (state.clone(), state.clone());
            let mut root = div()
                .id(revision.item_id(ix))
                .role(Role::ListBoxOption)
                .aria_label(label.clone())
                .aria_selected(selected);
            if highlighted {
                root = root.aria_active_descendant();
            }
            let root = root
                .on_mouse_move(move |_, _, cx| {
                    move_state.update(cx, |s, cx| {
                        if s.open && s.revision == revision && s.highlighted_index != Some(ix) {
                            s.typeahead.clear();
                            s.highlighted_index = Some(ix);
                            cx.notify();
                        }
                    })
                })
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    click_state.update(cx, |s, cx| s.pick(ix, revision, window, cx));
                });
            draw(
                OptionRow {
                    root,
                    item,
                    label,
                    selected,
                    highlighted,
                },
                cx,
            )
        });
    if s.search_input().is_some() {
        rows.role(Role::ListBox)
    } else {
        rows
    }
}
