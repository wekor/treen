//! Search field, group headings and command rows.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::command::{self, CommandLine, CommandRow, OnRun};

use super::{Command, CommandItem};
use crate::style::BORDER_WIDTH;
use crate::{ActiveTheme as _, Dialog, Icon, IconName, Input, Kbd, Separator, Sizable as _, Size, tr};

const LIST_HEIGHT: Rems = rems(18.);

pub(super) fn dialog(mut d: Dialog, mut command: Command, window: &Window, cx: &App) -> Dialog {
    let theme = cx.theme();
    let height = window.viewport_size().height;
    let margin = theme.space().s32 * 0.5;
    // Group padding and separators scroll with the results.
    let fixed = Size::Medium.control_height(theme) + theme.space().s4 * 3.;
    let limit = command
        .max_height
        .unwrap_or_else(|| LIST_HEIGHT.to_pixels(window.rem_size()));
    // Anchor the search field independently of the result count. Move up to fit short windows.
    let top = (height / 3.).floor().min(height - margin - fixed - limit).max(margin);
    let list_height = limit.min((height - top - fixed - margin).max(Pixels::ZERO));
    crate::overlay::move_width(command.style(), d.style());
    d.mt(top)
        .mb_auto()
        .p_0()
        .close_button(false)
        .accessibility_label(tr("command.palette"))
        .child(command.max_height(list_height))
}

impl RenderOnce for Command {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let placeholder = self.placeholder.unwrap_or_else(|| tr("command.placeholder").into());
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));

        let before = self.before_select;
        let dialog = self.dialog;
        let in_dialog = dialog.is_some();
        let run: OnRun<CommandItem> = Rc::new(move |item, window, cx| {
            if let Some(id) = dialog
                && !id.close_for_action(window, cx)
            {
                return;
            }
            if let Some(f) = &before {
                f(window, cx);
            }
            if let Some(on_select) = &item.on_select {
                on_select(window, cx);
            }
        });

        let theme = cx.theme();
        let space = theme.space();
        let row_height = Size::Medium.control_height(theme);
        let commands = state.read(cx);
        let lines = commands.lines();
        let tint = theme.input.opacity(0.3);
        let field = Input::new(&input)
            .prefix(
                Icon::new(IconName::Search)
                    .with_size(Size::Medium)
                    .text_color(theme.muted_foreground.opacity(0.5)),
            )
            .gap(space.s6)
            .shadow_none()
            .border_color(tint)
            .bg(tint);
        let search = div()
            .flex_none()
            .px(space.s4)
            .pt(space.s4)
            .child(crate::field::outside_field(field));
        let body = if lines.is_empty() {
            div()
                .py(space.s24)
                .text_center()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(self.empty.unwrap_or_else(|| tr("common.no_match").into()))
        } else {
            let max_height = self
                .max_height
                .unwrap_or_else(|| LIST_HEIGHT.to_pixels(window.rem_size()));
            commands.set_estimated_row_height(row_height);
            let mut height = row_height * lines.len() as f32 + space.s4;
            // Only a short list needs its exact content height.
            if height < max_height {
                for (line, entry) in lines.iter().enumerate() {
                    if commands.starts_group(line) {
                        if line > 0 {
                            height += space.s4 + BORDER_WIDTH;
                        }
                        if matches!(entry, CommandLine::Item(_)) {
                            height += space.s4;
                        }
                    }
                }
            }
            let source = state.clone();
            let rows = command::list_with_index(&state, run.clone(), cx, move |line, row, cx| {
                let commands = source.read(cx);
                let space = cx.theme().space();
                let start = commands.starts_group(line);
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(start && line > 0, |d| d.pt(space.s4).child(Separator::horizontal()))
                    .when(line + 1 == commands.lines().len(), |d| d.pb(space.s4))
                    .child(
                        div()
                            .when(start && matches!(row, CommandRow::Item { .. }), |d| d.pt(space.s4))
                            .child(Self::row(row, in_dialog, cx)),
                    )
                    .into_any_element()
            })
            .w_full()
            .h(height.min(max_height));
            div().child(rows)
        };
        command::root(&state, run, cx)
            .when_some(self.label, |root, label| root.aria_label(label))
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .p(space.s4)
            // The dialog already paints the rounded surface, including during its fade.
            .when(!in_dialog, |root| root.rounded(theme.radius().r14).bg(theme.popover))
            .border_color(theme.border)
            .text_color(theme.popover_foreground)
            .map(crate::overrides(&self.style))
            .child(search)
            .child(body)
    }
}

impl Command {
    fn row(row: CommandRow<'_, CommandItem>, in_dialog: bool, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let height = Size::Medium.control_height(theme);
        let space = theme.space();
        let frame = div().w_full().h(height).px(space.s4);
        let (root, item, label, highlighted) = match row {
            CommandRow::Heading(heading) => {
                return frame
                    .relative()
                    .pt(space.s4)
                    .flex()
                    .items_center()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.muted_foreground)
                    .child(div().px(space.s8).min_w_0().truncate().child(heading.clone()))
                    .into_any_element();
            }
            CommandRow::Item {
                root,
                item,
                label,
                highlighted,
            } => (root, item, label, highlighted),
        };
        let shortcut = item
            .shortcut
            .as_ref()
            .map(|key| SharedString::from(Kbd::format_for(key, cx.platform_info().os)));
        let option = root
            .size_full()
            .px(space.s8)
            .flex()
            .items_center()
            .gap(space.s8)
            .rounded(if in_dialog {
                theme.radius().r10
            } else {
                theme.radius().r6
            })
            .text_size(Size::Medium.control_text_size(theme))
            .when(highlighted, |d| d.bg(theme.muted).text_color(theme.foreground))
            .when(item.disabled, |d| d.opacity(theme.tokens().disabled_opacity))
            .when_some(shortcut.clone(), |d, keys| d.aria_keyshortcuts(keys))
            .children(
                item.icon
                    .clone()
                    .map(|icon| div().flex_none().text_size(theme.icon().i16).child(icon)),
            )
            .child(div().flex_1().min_w_0().truncate().child(label))
            .when_some(shortcut, |d, keys| {
                d.child(Kbd::hint(&keys).when(!highlighted, |d| d.text_color(theme.muted_foreground)))
            });
        frame.child(option).into_any_element()
    }
}
