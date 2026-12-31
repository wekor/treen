//! Add a hint without putting a second focus target around a form control.

use treen::base::input::ClipboardAction;
use treen::gpui::*;
use treen::{Checkbox, Input, InputState, Pressable, Radio, RadioGroup, Switch, Tooltip};

use super::{Variant, localized, variant};
use crate::tr;

pub(super) const CHECKBOX: Variant = variant(
    "names.checkbox",
    |p, cx| {
        let checked = p.window.use_state(cx, |_, _| true);
        Checkbox::new("remember")
            .label(tr("hints.remember"))
            .checked(*checked.read(cx))
            .tooltip(tr("hints.remember_hint"))
            .on_change(move |&value, _, cx| checked.write(cx, value))
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Checkbox, prelude::*};

let checked = window.use_state(cx, |_, _| true);
Checkbox::new("remember").label("Remember me")
    .checked(*checked.read(cx))
    .tooltip("Stay signed in on this device.")
    .on_change(move |&value, _, cx| checked.write(cx, value))"#,
            r#"use treen::{Checkbox, prelude::*};

let checked = window.use_state(cx, |_, _| true);
Checkbox::new("remember").label("记住我")
    .checked(*checked.read(cx))
    .tooltip("在这台设备上保持登录。")
    .on_change(move |&value, _, cx| checked.write(cx, value))"#,
        )
    },
);

pub(super) const RADIO: Variant = variant(
    "names.radio",
    |p, cx| {
        let choice = p.window.use_state(cx, |_, _| ElementId::from("photo"));
        RadioGroup::new(p.id)
            .axis(Axis::Horizontal)
            .accessibility_label(tr("media_type"))
            .selected_id(choice.read(cx).clone())
            .gap_5()
            .children(
                [("photo", "image_hint"), ("video", "video_hint")]
                    .map(|(id, hint)| Radio::new(id).label(tr(id)).tooltip(tr(hint))),
            )
            .on_change(move |id, _, cx| choice.write(cx, id.clone()))
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Radio, RadioGroup, gpui::*};

let choice = window.use_state(cx, |_, _| ElementId::from("Photos"));
let options = [
    ("Photos", "Photos will be saved as JPEG files."),
    ("Videos", "Videos will be saved as MP4 files."),
];

RadioGroup::new("media").axis(Axis::Horizontal).gap_5()
    .accessibility_label("Export media").selected_id(choice.read(cx).clone())
    .children(options.map(|(id, hint)| Radio::new(id).label(id).tooltip(hint)))
    .on_change(move |id, _, cx| choice.write(cx, id.clone()))"#,
            r#"use treen::{Radio, RadioGroup, gpui::*};

let choice = window.use_state(cx, |_, _| ElementId::from("照片"));
let options = [("照片", "照片将导出为 JPEG 文件。"), ("视频", "视频将导出为 MP4 文件。")];

RadioGroup::new("media").axis(Axis::Horizontal).gap_5()
    .accessibility_label("导出内容").selected_id(choice.read(cx).clone())
    .children(options.map(|(id, hint)| Radio::new(id).label(id).tooltip(hint)))
    .on_change(move |id, _, cx| choice.write(cx, id.clone()))"#,
        )
    },
);

pub(super) const SWITCH: Variant = variant(
    "names.switch",
    |p, cx| {
        let enabled = p.window.use_state(cx, |_, _| false);
        Switch::new("sync")
            .checked(*enabled.read(cx))
            .label(tr("auto_sync"))
            .tooltip(tr("sync_on"))
            .tooltip_show_delay(std::time::Duration::from_millis(250))
            .on_change(move |&value, _, cx| enabled.write(cx, value))
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Switch, prelude::*};

let enabled = window.use_state(cx, |_, _| false);
Switch::new("sync").label("Automatic sync")
    .checked(*enabled.read(cx))
    .tooltip("Changes sync across devices on save.")
    .tooltip_show_delay(std::time::Duration::from_millis(250))
    .on_change(move |&value, _, cx| enabled.write(cx, value))"#,
            r#"use treen::{Switch, prelude::*};

let enabled = window.use_state(cx, |_, _| false);
Switch::new("sync").label("自动同步")
    .checked(*enabled.read(cx))
    .tooltip("更改会在保存时同步到其他设备。")
    .tooltip_show_delay(std::time::Duration::from_millis(250))
    .on_change(move |&value, _, cx| enabled.write(cx, value))"#,
        )
    },
);

pub(super) const SHORTCUT: Variant = variant(
    "examples.shortcut",
    |p, cx| {
        let file = p
            .window
            .use_state(cx, |w, cx| InputState::new(w, cx).default_value("notes.md"));
        let focus = file.focus_handle(cx);
        Pressable::new(p.id)
            .role(Role::Group)
            .tab_stop(false)
            .w(px(224.))
            .child(Input::new(&file).accessibility_label(tr("hints.filename")))
            .tooltip(move |w, cx| {
                Tooltip::for_action(tr("hints.select_all"), &ClipboardAction::SelectAll, &focus, w, cx)
                    .description(tr("hints.replace"))
                    .build(w, cx)
            })
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Input, InputState, Pressable, Tooltip, base::input::ClipboardAction, gpui::*};

let file = window.use_state(cx, |w, cx| InputState::new(w, cx).default_value("notes.md"));
let focus = file.focus_handle(cx);
Pressable::new("hint").role(Role::Group).tab_stop(false).w(px(224.))
    .child(Input::new(&file).accessibility_label("Filename"))
    .tooltip(move |w, cx| {
        Tooltip::for_action("Select all", &ClipboardAction::SelectAll, &focus, w, cx)
            .description("Select the filename to replace it.")
            .build(w, cx)
    })"#,
            r#"use treen::{Input, InputState, Pressable, Tooltip, base::input::ClipboardAction, gpui::*};

let file = window.use_state(cx, |w, cx| InputState::new(w, cx).default_value("notes.md"));
let focus = file.focus_handle(cx);
Pressable::new("hint").role(Role::Group).tab_stop(false).w(px(224.))
    .child(Input::new(&file).accessibility_label("文件名"))
    .tooltip(move |w, cx| {
        Tooltip::for_action("全选", &ClipboardAction::SelectAll, &focus, w, cx)
            .description("选中整个文件名，方便重新命名。")
            .build(w, cx)
    })"#,
        )
    },
);
