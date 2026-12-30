use crate::adapters;
use gpui::*;
use harness::{Scene, *};
use std::rc::Rc;
use ui::{ButtonCommon as _, CommonAnimationExt as _, IconName as I, Toggleable as _};

pub fn supports(name: &str) -> bool {
    matches!(
        name,
        "alert"
            | "alert_dialog"
            | "avatar_image"
            | "badge"
            | "button"
            | "checkbox"
            | "icon"
            | "image"
            | "kbd"
            | "link_active"
            | "list"
            | "menu"
            | "submenu"
            | "minimal"
            | "popover"
            | "progress"
            | "radio"
            | "scrollbar"
            | "select"
            | "separator"
            | "spinner"
            | "switch"
            | "table"
            | "tabs"
            | "tooltip"
            | "tree"
            | "typography"
    )
}

pub fn build(name: &'static str, window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    match name {
        "menu" | "submenu" | "select" | "popover" => return crate::popups::new(name, window, cx),
        "image" => return shared::images(|src| img(src).size(px(32.))),
        "avatar_image" => return shared::images(adapters::avatar),
        "typography" => return shared::labels(adapters::label),
        "scrollbar" => return shared::scrollbar(adapters::scrollbar),
        _ => {}
    }
    let keys = ["cmd-s", "ctrl-shift-p", "alt-enter", "escape"].map(|key| {
        let stroke =
            KeybindingKeystroke::new_with_mapper(Keystroke::parse(key).unwrap(), false, cx.keyboard_mapper().as_ref());
        Rc::from([stroke])
    });
    let table = (name == "table").then(|| cx.new(|cx| ui::TableInteractionState::new(cx)));
    let tree = if name == "tree" {
        (0..TREE_FOLDERS)
            .flat_map(|f| {
                std::iter::once(format!("Folder {f}")).chain((0..TREE_LEAVES).map(move |i| format!("Item {f}.{i}")))
            })
            .map(SharedString::from)
            .collect()
    } else {
        vec![]
    };
    Box::new(Page {
        name,
        keys,
        table,
        tree: Rc::new(tree),
    })
}

struct Page {
    name: &'static str,
    keys: [Rc<[KeybindingKeystroke]>; 4],
    table: Option<Entity<ui::TableInteractionState>>,
    tree: Rc<Vec<SharedString>>,
}

fn wrap() -> Div {
    div()
        .size_full()
        .overflow_hidden()
        .p_4()
        .flex()
        .flex_wrap()
        .content_start()
        .gap_2()
}
fn column() -> Div {
    div().size_full().overflow_hidden().p_4().flex().flex_col().gap_2()
}

impl Scene for Page {
    fn setup(&mut self, _: &mut Window, _: &mut Context<Host>) -> After {
        if !self.redraw() { hover(content_center()) } else { None }
    }
    fn step(&mut self, frame: usize, _: &mut Window, _: &mut Context<Host>) -> After {
        if self.name == "tooltip" {
            let i = frame / TOOLTIP_DWELL % TOOLTIPS;
            hover(point(
                px(16. + (i % 20) as f32 * 56. + 28.),
                px(16. + (i / 20) as f32 * 32. + 16.),
            ))
        } else if !self.redraw() {
            scroll()
        } else {
            None
        }
    }
    fn redraw(&self) -> bool {
        !matches!(self.name, "list" | "tree" | "table")
    }
    fn render(&mut self, frame: usize, _: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        match self.name {
            "radio" => div()
                .flex()
                .flex_wrap()
                .gap_4()
                .p_4()
                .children((0..RADIO_GROUPS).map(|g| {
                    let selected = (g + frame) % RADIO_OPTIONS;
                    div()
                        .id(("group", g))
                        .role(Role::RadioGroup)
                        .w(px(150.))
                        .flex()
                        .flex_col()
                        .children(
                            (0..RADIO_OPTIONS)
                                .map(|j| ui::ChoiceCard::radio(("choice", j), format!("Choice {j}"), j == selected)),
                        )
                })),
            "alert_dialog" => {
                let page = div().size_full().relative().child(
                    div().p_4().child(
                        ui::Button::new("save", "Save")
                            .style(ui::ButtonStyle::Filled)
                            .start_icon(ui::Icon::new(I::Check)),
                    ),
                );
                if frame % OVERLAY_PERIOD < OVERLAY_PERIOD / 2 {
                    page.child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(black().opacity(0.4))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                ui::AlertModal::new("discard")
                                    .title("Discard changes?")
                                    .child("Your unsaved edits to this profile will be lost.")
                                    .primary_action("Continue")
                                    .dismiss_label("Cancel"),
                            ),
                    )
                } else {
                    page
                }
            }
            "badge" => wrap().children((0..BADGES).map(|i| {
                let c = [
                    ui::Color::Default,
                    ui::Color::Accent,
                    ui::Color::Success,
                    ui::Color::Error,
                ][i % 4];
                let color = c.color(cx);
                let outline = (i + frame).is_multiple_of(2);
                ui::Chip::new(format!("Tag {i}"))
                    .height(px(20.))
                    .label_color(c)
                    .bg_color(color.opacity(if outline { 0. } else { 0.12 }))
                    .border_color(color.opacity(if outline { 0.5 } else { 0. }))
            })),
            "link_active" => wrap().children(
                (0..LINKS).map(|i| ui::ButtonLink::new(format!("Link {i}"), "https://example.invalid").no_icon(true)),
            ),
            "spinner" => wrap().children((0..SPINNERS).map(|i| {
                div()
                    .id(("slot", i))
                    .child(ui::Icon::new(I::LoadCircle).with_rotate_animation(1))
            })),
            "icon" => wrap().children((0..ICONS).map(|i| {
                ui::Icon::new(
                    [
                        I::Check,
                        I::Close,
                        I::MagnifyingGlass,
                        I::Settings,
                        I::Star,
                        I::Bell,
                        I::Clock,
                        I::Copy,
                        I::Info,
                        I::Person,
                    ][i % 10],
                )
            })),
            "minimal" => div().p_4().child(
                ui::Button::new("save", "Save")
                    .style(ui::ButtonStyle::Filled)
                    .start_icon(ui::Icon::new(I::Check)),
            ),
            "button" => div().flex().flex_wrap().gap_2().p_4().children((0..BUTTONS).map(|i| {
                use ui::ButtonStyle::*;
                ui::Button::new(("button", i), format!("Button {i}"))
                    .style([Filled, OutlinedGhost, Outlined, Subtle][i % 4])
                    .loading((i + frame).is_multiple_of(10))
            })),
            "checkbox" => div()
                .flex()
                .flex_wrap()
                .gap_3()
                .p_4()
                .children((0..CHECKBOXES).map(|i| {
                    ui::Checkbox::new(("checkbox", i), ((i + frame).is_multiple_of(2)).into())
                        .label(format!("Option {i}"))
                })),
            "switch" => div().flex().flex_wrap().gap_3().p_4().children((0..SWITCHES).map(|i| {
                // Zed only draws the label when its position is explicit.
                ui::Switch::new(("switch", i), ((i + frame).is_multiple_of(2)).into())
                    .label(format!("Setting {i}"))
                    .label_position(ui::SwitchLabelPosition::End)
            })),
            "separator" => column().children((0..SEPARATORS).flat_map(|i| {
                [
                    div().child(format!("Row {i}")).into_any_element(),
                    ui::Divider::horizontal().into_any_element(),
                ]
            })),
            "alert" => column().children((0..ALERTS).map(|i| {
                use ui::Severity::*;
                ui::Callout::new()
                    .severity([Info, Success, Warning, Error][i % 4])
                    .title(format!("Alert {i}"))
                    .description("The changes were saved to this device.")
            })),
            "progress" => column().children((0..PROGRESS_BARS).map(|i| {
                div().flex_none().child(ui::ProgressBar::new(
                    ("progress", i),
                    ((i * 7 + frame) % 101) as f32,
                    100.,
                    cx,
                ))
            })),
            "kbd" => {
                wrap().children((0..KBDS).map(|i| ui::KeyBinding::from_keystrokes(self.keys[i % 4].clone(), false)))
            }
            "tabs" => {
                let selected = frame % TABS;
                div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(ui::TabBar::new("tabs").children((0..TABS).map(|i| {
                        ui::Tab::new(("tab", i))
                            .toggle_state(i == selected)
                            .child(ui::Label::new(format!("Tab {i}")))
                    })))
                    .child(div().child(format!("Content {selected}")))
            }
            "tooltip" => div()
                .p(px(16.))
                .child(div().w(px(1120.)).flex().flex_wrap().children((0..TOOLTIPS).map(|i| {
                    div()
                        .w(px(56.))
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            ui::Button::new(("tip", i), format!("{i}"))
                                .size(ui::ButtonSize::Compact)
                                .tooltip(ui::Tooltip::text(format!("Tooltip {i}"))),
                        )
                }))),
            "list" => div().size_full().child(
                uniform_list("rows", LIST_ROWS, |range, _, _| {
                    range
                        .map(|i| {
                            div()
                                .id(("row", i))
                                .h(px(ROW_HEIGHT))
                                .w_full()
                                .flex()
                                .items_center()
                                .gap_3()
                                .px_3()
                                .child(ui::Icon::new(
                                    [I::Bell, I::Clock, I::Copy, I::MagnifyingGlass, I::Star][i % 5],
                                ))
                                .child(div().w(px(160.)).child(format!("Row {i}")))
                                .child(div().flex_1().child(format!("Secondary text for item {i}")))
                                .child(ui::Button::new(("open", i), "Open").size(ui::ButtonSize::Compact))
                        })
                        .collect()
                })
                .size_full(),
            ),
            "tree" => {
                let tree = self.tree.clone();
                div().size_full().child(
                    uniform_list("rows", tree.len(), move |range, _, _| {
                        range
                            .map(|i| {
                                let folder = i % (TREE_LEAVES + 1) == 0;
                                ui::TreeViewItem::new(("tree", i), tree[i].clone())
                                    .root_item(folder)
                                    .expanded(folder)
                            })
                            .collect()
                    })
                    .size_full(),
                )
            }
            "table" => div().size_full().text_sm().child(
                ui::Table::new(TABLE_COLUMNS)
                    .interactable(self.table.as_ref().unwrap())
                    .width_config(ui::ColumnWidthConfig::explicit(vec![
                        px(TABLE_COLUMN_WIDTH);
                        TABLE_COLUMNS
                    ]))
                    .header(
                        (0..TABLE_COLUMNS)
                            .map(|c| div().h(px(27.)).child(format!("C{c}")))
                            .collect(),
                    )
                    .uniform_list("rows", TABLE_ROWS, |range, _, _| {
                        range
                            .map(|r| {
                                (0..TABLE_COLUMNS)
                                    .map(|c| div().h(px(31.)).child(format!("R{r}C{c}")).into_any_element())
                                    .collect()
                            })
                            .collect()
                    }),
            ),
            _ => panic!("unmatched Zed component: {}", self.name),
        }
        .into_any_element()
    }
}
