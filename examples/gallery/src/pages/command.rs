use treen::gpui::*;
use treen::theme::{ActiveTheme as _, CONTAINER_SM};
use treen::{Command, CommandGroup, CommandItem, CommandState, IconName};

use super::{Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        let command = p.examples.usage_command.get_or_init(|| usage(p.window, cx));
        framed(command, cx)
    },
    |_| {
        r#"use treen::{Command, CommandGroup, CommandItem, CommandState};

// 创建一次，保存在视图里
let command = cx.new(|cx| {
    let group = CommandGroup::untitled()
        .item(CommandItem::new("新建项目").on_select(|window, cx| { /* … */ }))
        .item(CommandItem::new("文件"));
    CommandState::new(vec![group], window, cx)
});
Command::new(&command)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |p, cx| {
            let command = p.examples.inline_command.get_or_init(|| {
                let group = CommandGroup::untitled().items([
                    item("palette.home", IconName::House),
                    item("palette.inbox", IconName::Inbox),
                    item("palette.documents", IconName::FileText),
                ]);
                cx.new(|cx| CommandState::new(vec![group], p.window, cx))
            });
            framed(command, cx)
        },
        |_| {
            r#"use treen::{Command, CommandGroup, CommandItem, CommandState, IconName};

let command = window.use_keyed_state("commands", cx, |window, cx| {
    let group = CommandGroup::untitled().items([
        CommandItem::new("主页").icon(IconName::House),
        CommandItem::new("收件箱").icon(IconName::Inbox),
        CommandItem::new("文档").icon(IconName::FileText),
    ]);
    CommandState::new(vec![group], window, cx)
});
Command::new(&command)"#
        },
    ),
    variant(
        "examples.groups",
        |p, cx| {
            let command = p.examples.grouped_command.get_or_init(|| state(p.window, cx));
            framed(command, cx)
        },
        |_| {
            r#"use treen::gpui::Keystroke;
use treen::{Command, CommandGroup, CommandItem, CommandState, IconName};

let groups = vec![
    CommandGroup::new("项目")
        .item(CommandItem::new("新建项目").icon(IconName::Plus).on_select(|window, cx| { /* … */ }))
        .item(CommandItem::new("文件").icon(IconName::Folder).keywords(["docs"]))
        .item(CommandItem::new("照片").icon(IconName::Image).disabled(true)),
    CommandGroup::new("设置")
        .item(CommandItem::new("个人资料").icon(IconName::User))
        .item(
            CommandItem::new("设置")
                .icon(IconName::Settings)
                .shortcut(Keystroke::parse("cmd-,").unwrap()),
        ),
];
let command = cx.new(|cx| CommandState::new(groups, window, cx));
Command::new(&command).placeholder("输入命令或搜索…")"#
        },
    ),
    variant(
        "examples.dialog",
        |p, _| {
            let dialog = p.examples.dialog_command.clone();
            p.trigger("open")
                .on_click(move |_, window, cx| {
                    treen::open_command(dialog.get_or_init(|| state(window, cx)), window, cx);
                })
                .into_any_element()
        },
        |_| {
            r#"// 在宿主里把它绑定到 Cmd-K 之类的快捷键
Button::new("open").label("打开").on_click(move |_, window, cx| {
    treen::open_command(&command, window, cx);
})"#
        },
    ),
    variant(
        "examples.wide",
        |p, _| {
            let dialog = p.examples.dialog_command.clone();
            p.trigger("open")
                .on_click(move |_, window, cx| {
                    let command = dialog.get_or_init(|| state(window, cx));
                    Command::new(command).w(px(520.)).open(window, cx);
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{Styled as _, px};

Command::new(&command).w(px(520.)).open(window, cx);"#
        },
    ),
    variant(
        "examples.scrollable",
        |p, _| {
            p.trigger("open")
                .on_click(|_, window, cx| {
                    let groups = scrollable_groups(cx.platform_info().os);
                    let command = cx.new(|cx| CommandState::new(groups, window, cx));
                    treen::open_command(&command, window, cx);
                })
                .into_any_element()
        },
        |_| {
            r#"let navigation = CommandGroup::new("导航")
    .item(CommandItem::new("主页").icon(IconName::House))
    .item(CommandItem::new("收件箱").icon(IconName::Inbox));
let actions = CommandGroup::new("操作")
    .items((1..=12).map(|i| CommandItem::new(format!("打开文件 {i}"))));
let command = cx.new(|cx| CommandState::new(vec![navigation, actions], window, cx));
treen::open_command(&command, window, cx);"#
        },
    ),
];

fn framed(command: &Entity<CommandState>, cx: &App) -> AnyElement {
    Command::new(command)
        .max_w(CONTAINER_SM)
        .border_1()
        .shadow_sm()
        .border_color(cx.theme().border)
        .into_any_element()
}

fn item(key: &'static str, icon: IconName) -> CommandItem {
    CommandItem::new(tr(key))
        .icon(icon)
        .on_select(move |window, cx| note(tr(key), window, cx))
}

fn groups() -> Vec<CommandGroup> {
    vec![
        CommandGroup::new(tr("project"))
            .item(item("new", IconName::Plus))
            .item(item("files", IconName::Folder).keywords(["docs"]))
            .item(item("photo", IconName::Image).disabled(true)),
        CommandGroup::new(tr("settings"))
            .item(item("profile", IconName::User))
            .item(item("settings", IconName::Settings).shortcut(Keystroke::parse("cmd-,").unwrap())),
    ]
}

fn scrollable_groups(os: OperatingSystem) -> Vec<CommandGroup> {
    let shortcut = |key, icon, keys| item(key, icon).shortcut(Keystroke::parse_with_os(keys, os).unwrap());
    vec![
        CommandGroup::new(tr("palette.navigation")).items([
            shortcut("palette.home", IconName::House, "secondary-h"),
            shortcut("palette.inbox", IconName::Inbox, "secondary-i"),
            shortcut("palette.documents", IconName::FileText, "secondary-d"),
            shortcut("palette.folders", IconName::Folder, "secondary-f"),
        ]),
        CommandGroup::new(tr("palette.actions")).items([
            shortcut("palette.new_file", IconName::Plus, "secondary-n"),
            shortcut("palette.new_folder", IconName::FolderPlus, "secondary-shift-n"),
            shortcut("copy", IconName::Copy, "secondary-c"),
            shortcut("palette.cut", IconName::Scissors, "secondary-x"),
            shortcut("palette.paste", IconName::Clipboard, "secondary-v"),
            item("palette.delete", IconName::Trash),
        ]),
        CommandGroup::new(tr("palette.view")).items([
            item("palette.grid", IconName::Grid2x2),
            item("palette.list", IconName::List),
            item("palette.zoom_in", IconName::ZoomIn),
            item("palette.zoom_out", IconName::ZoomOut),
        ]),
        CommandGroup::new(tr("palette.account")).items([
            item("profile", IconName::User),
            item("palette.billing", IconName::CreditCard),
            shortcut("settings", IconName::Settings, "secondary-,"),
            item("palette.notifications", IconName::Bell),
            item("palette.help", IconName::CircleQuestionMark),
        ]),
        CommandGroup::new(tr("palette.tools")).items([
            item("palette.calculator", IconName::Calculator),
            item("names.calendar", IconName::Calendar),
            item("palette.image_editor", IconName::Image),
            item("palette.code_editor", IconName::Code),
        ]),
    ]
}

fn usage(window: &mut Window, cx: &mut Context<Gallery>) -> Entity<CommandState> {
    let group = CommandGroup::untitled()
        .item(item("new", IconName::Plus))
        .item(item("files", IconName::Folder));
    cx.new(|cx| CommandState::new(vec![group], window, cx))
}

fn state(window: &mut Window, cx: &mut App) -> Entity<CommandState> {
    cx.new(|cx| CommandState::new(groups(), window, cx))
}
