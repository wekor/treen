//! Keyboard commands from the search editor, list box semantics and pointer interaction.

use std::rc::Rc;

use super::{CommandEntry, CommandLine, CommandState};
use crate::Step;
use crate::input::{InputState, Navigation};
use gpui::*;

/// What the view does with a command the user ran. It is called outside any state update.
pub type OnRun<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// A visible line. Style the supplied root and add the caller's content.
pub enum CommandRow<'a, T> {
    /// The heading above a group that has matches.
    Heading(&'a SharedString),
    /// A command.
    Item {
        /// The interactive list box option, with its accessible name and state.
        root: Stateful<Div>,
        /// The command to draw.
        item: &'a T,
        /// The same text used for accessibility and search.
        label: SharedString,
        /// Whether the pointer or keyboard currently targets this command.
        highlighted: bool,
    },
}

/// Wrap the search editor and the list. Up, Down and Enter typed in the editor drive the list.
/// Escape and keys owned by an active input method stay with the editor.
pub fn root<T: CommandEntry>(state: &Entity<CommandState<T>>, run: OnRun<T>, cx: &App) -> Stateful<Div> {
    let input = state.read(cx).input.clone();
    let target = state.clone();
    let root = div().id(("command", state.entity_id()));
    InputState::combo_box_root(&input, root, cx)
        .aria_expanded(!state.read(cx).lines.is_empty())
        .capture_action(move |key: &Navigation, window, cx| {
            if input.read(cx).is_composing() {
                return;
            }
            match key {
                Navigation::Up => target.update(cx, |s, cx| s.move_highlight(Step::Previous, cx)),
                Navigation::Down => target.update(cx, |s, cx| s.move_highlight(Step::Next, cx)),
                Navigation::Enter { .. } => {
                    let Some(item) = target.read(cx).confirm() else {
                        return;
                    };
                    run(&item, window, cx);
                }
                Navigation::Escape => return,
            }
            cx.stop_propagation();
        })
}

/// Bind the visible lines to the persistent list. Events from a previous
/// query or data revision cannot target replacement commands at the same index.
pub fn list<T: CommandEntry>(
    state: &Entity<CommandState<T>>,
    run: OnRun<T>,
    cx: &App,
    draw: impl Fn(CommandRow<'_, T>, &App) -> AnyElement + 'static,
) -> Stateful<Div> {
    list_with_index(state, run, cx, move |_, row, cx| draw(row, cx))
}

/// Like [`list`], also providing the line index in the filtered list, including headings.
pub fn list_with_index<T: CommandEntry>(
    state: &Entity<CommandState<T>>,
    run: OnRun<T>,
    cx: &App,
    draw: impl Fn(usize, CommandRow<'_, T>, &App) -> AnyElement + 'static,
) -> Stateful<Div> {
    let s = state.read(cx);
    let state = state.clone();
    // GPUI carries a pending mouse-down across frames by element ID. Scope the
    // rows to this revision so a fresh click handler cannot inherit an old press.
    let revision = s.revision;
    s.list
        .render(("command-lines", revision), s.lines.len(), move |line, _, cx| {
            let s = state.read(cx);
            let index = match s.lines.get(line) {
                Some(&CommandLine::Item(index)) => index,
                Some(&CommandLine::Heading(group)) => match s.heading(group) {
                    Some(heading) => return draw(line, CommandRow::Heading(heading), cx),
                    None => return div().into_any_element(),
                },
                None => return div().into_any_element(),
            };
            let item = &s.items[index];
            let label = item.label();
            let highlighted = s.highlighted_line == Some(line);
            let mut root = div()
                .id(("command-item", index))
                .role(Role::ListBoxOption)
                .aria_label(label.clone())
                .aria_selected(highlighted);
            if highlighted {
                root = root.aria_active_descendant();
            }
            if item.disabled() {
                root = root.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
            } else {
                let (move_state, click_state, run) = (state.clone(), state.clone(), run.clone());
                root = root
                    .on_mouse_move(move |_, _, cx| {
                        move_state.update(cx, |s, cx| {
                            if s.revision == revision && s.highlighted_line != Some(line) {
                                s.highlighted_line = Some(line);
                                cx.notify();
                            }
                        })
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(item) = click_state.read(cx).pick(line, revision) {
                            run(&item, window, cx);
                        }
                    });
            }
            // Keep keyboard focus in the search editor.
            let root = root.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
            draw(
                line,
                CommandRow::Item {
                    root,
                    item,
                    label,
                    highlighted,
                },
                cx,
            )
        })
        .role(Role::ListBox)
}
