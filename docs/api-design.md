# Treen 应用接入指南

[快速开始](../README.md#quick-start) · [已有应用](#迁移已有应用) · [组件用法](#业务交互) · [回调与回填](#回调与回填) · [动画](#动画与过渡) · [资源](#资源目录)

## 开窗

和 [Gallery](../examples/gallery/Cargo.toml) 一样，应用只需依赖 [`treen`](../src/lib.rs)。通过 `treen::gpui` 使用 GPUI 原生布局、事件和窗口类型，通过 `treen::{Button, Input}` 等导入组件。两者使用同一份 GPUI，原生元素与组件可以直接嵌套。

写视图时，用 `use treen::{Button, prelude::*};` 按名称导入组件和常用接口。`div()` 负责布局，普通文字可以直接传给 `.child("正文")`。需要统一的正文、标题或辅助文字样式时，导入 `Typography`，使用 `Typography::body(...)`、`Typography::heading(...)` 或 `Typography::muted(...)`。

用 `Typography::code(code)` 显示行内代码。等宽字体沿用正文的字号、字重和行高，默认字重为 400。圆角背景使用主题的 `muted` 颜色，左右各留一档 `s4` 间距。已有背景的源码面板可使用 `Typography::body(source).font_family(cx.theme().font().mono.clone())`，见 [Gallery 的源码展示](../examples/gallery/src/shell/detail.rs)。

需要选词、拖选和复制时，写 `Typography::code(code).selectable(true)`。正文和标题也支持这一选项。语法高亮可以通过 `.with_highlights(ranges)` 设置，复制时保留原文。选区只覆盖构造时传入的字符串或 `text!`，附加的图标等子元素仍可独立交互。在循环里给每行容器设置稳定的 ID，或用 `text!(id = row_id, code)` 区分同一位置创建的文本。

双击后拖动可按词选择，三击后拖动可按整行选择，自动折行不会把一行拆开。按住 Shift 点击另一段可从原来的起点扩选。拖到滚动区域的上边缘或下边缘会自动滚动。同一区域内的可选文本按绘制顺序复制，段落之间用换行分隔。侧栏、对话框、抽屉和弹出面板的选区各自独立。全选只作用于当前聚焦的文本块。

| [`treen::prelude::*`](../src/lib.rs) 导出的接口 | 常见用途 |
| --- | --- |
| `div`、`text!`、`px`、`relative` | 创建容器、文本，指定像素或相对尺寸 |
| `App`、`Window`、`WindowOptions`、`Entity`、`AnyElement`、`SharedString` | 访问应用和窗口，保存视图状态，传递元素和文字 |
| `gpui::prelude::*` | 提供 `Context`、`Render`、`IntoElement`、`Styled`、`ParentElement`、`FluentBuilder` 等，支持 `.child(...)`、`.when(...)` 等写法 |
| `ActiveTheme`、`ButtonVariants`、`Sizable`、`ScrollableElement` | 使用 `cx.theme()`、`.secondary()`、`.small()`、`.overflow_y_scrollbar()` |

其他原生类型从 `treen::gpui` 导入。让头像等已有内容可点击时，直接用 `treen::Pressable::new(id).accessibility_label(name).child(avatar).on_click(handler)`。它处理鼠标、键盘和辅助技术的激活操作，外观由调用方设置。需要手形光标和键盘焦点环时，可参考 [Gallery 的头像示例](../examples/gallery/src/pages/avatar.rs)。圆形头像用 `treen::halo(cx)` 绘制外圈，卡片和列表行可用 `treen::focus_ring(cx)` 绘制内圈。

打开外部网址用 `Link::new("docs").label("GPUI 文档").href("https://docs.rs/gpui")`。应用内跳转用 `.on_click(...)`。同时设置时，激活链接会先执行回调，再由系统打开网址。多次设置 `.href(...)` 时以最后一次为准。设置 `.disabled(true)` 后，Tab 会跳过链接，点击也不会执行回调或打开网址。见 [Gallery 的链接示例](../examples/gallery/src/pages/link.rs)。

```rust
use treen::{Button, Sidebar, SidebarItem, prelude::*};

fn navigation(cx: &App) -> impl IntoElement {
    Sidebar::new("navigation")
        .item(SidebarItem::new("overview", "概览").active(true))
        .footer(Button::new("settings").secondary().label("设置"))
        .footer_style(|s| s.p(cx.theme().space().s12))
}
```

用 `treen::application()` 启动桌面应用。把视图构造函数交给 [`treen::init`](../crates/ui/src/surface/mod.rs)，再把返回的构造器传给 GPUI。

```rust
use treen::prelude::*;

treen::application().run(|cx| {
    cx.open_window(WindowOptions::default(), treen::init(Home::new))
        .detach_and_log_err(cx);
});
```

`Home::new` 接收 `&mut Window` 和 `&mut Context<Home>`，返回实现了 `Render` 的 `Home`。每个窗口使用同一个入口。带启动参数的页面可以像 [Gallery](../examples/gallery/src/main.rs) 一样使用闭包。

```rust
cx.open_window(options, treen::init(move |window, cx| Gallery::new(initial, window, cx)))
    .detach_and_log_err(cx);
```

### GPUI 宏

使用 `div()`、`text!`、`Render` 和现有组件时，直接按上面的方式导入即可。GPUI 0.3 的 `#[derive(IntoElement)]` 和 `actions!` 会生成以 `::gpui` 开头的路径。只依赖 `treen` 的项目用到这些宏时，在对应的 `main.rs` 或 `lib.rs` 顶层加上别名并导入 GPUI。

```rust
extern crate self as gpui;

use treen::gpui::*;
use treen::Button;

actions!(editor, [Save]);

#[derive(IntoElement)]
struct Toolbar;

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex().child(Button::new("save").label("保存")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Save), cx)))
    }
}
```

这个别名只在当前 crate 生效。已有 `gpui` 直接依赖的项目可以沿用原来的宏路径。用 `#[treen::gpui::test]` 模拟交互时，在开发依赖中给 `treen` 启用 `test-support`。测试模块按名称导入所需类型，避免 GPUI 的 `test` 宏覆盖 Rust 的 `#[test]`。见[可运行的点击测试](../examples/gallery/tests/single_dependency.rs)。

### 初始化时机

`init` 返回构造器。GPUI 创建窗口时，Treen 先安装缺少的应用默认值，再将窗口的 `rem` 设为当前主题字号。业务构造器可以直接读取 `cx.theme()` 和 `window.rem_size()`。切换主题后，根视图会在下一次渲染时同步字号。需要随主题缩放的布局请保留相对尺寸，避免长期保存首次换算的像素值。

| 范围 | 职责 |
| --- | --- |
| 宿主 | 选择平台、语言、应用资源、窗口参数和退出策略。可在开窗前安装[自定义主题](../README.md#customize-the-theme) |
| 每个 GPUI 应用 | 只在缺少主题时安装默认值。注册一次组件快捷键，所有接入的窗口共用一个按键监听器 |
| 每个窗口 | 设置字体、背景和焦点导航，读取系统的减少动效偏好，重新激活时同步偏好 |
| 业务视图 | 管理导航、页面布局、标题栏和应用状态 |
| 内部根视图 | 依次渲染业务视图、模态层、通知和右键菜单 |

GPUI 默认按需加载字体。宿主若希望缩短首屏文字的等待时间，可以在应用主题后、调用 `cx.open_window` 前预热一次。[Gallery 入口](../examples/gallery/src/main.rs) 对首页和数字输入框页调用 `treen::prewarm_tabular_numbers(cx)`，其余页面用 GPUI 的 `TextSystem::prewarm_fonts` 准备当前主题的正文字体。后台任务与开窗并行，不阻塞开窗请求。切换页面时不重复预热。预热仍消耗 CPU，宿主可以根据首屏测量结果决定是否启用。

表格和标签计数沿用宿主字体特性，默认无需预热。表格列宽由布局决定。要对齐金额末位，可用 `TableCell::text_right()` 或 `Column::right()`。需要逐位对齐时，仍可通过 GPUI 或主题显式启用 `tnum`。

预热沿用主题的字体族、正文字重和字体特性。尚未设置主题时会安装默认主题。显式关闭 `tnum` 或配置了不含 `tnum` 的其他字体特性时跳过预热。组件的布局、无障碍名称和调用方式保持不变。

### 窗口和弹层的生命周期

通过 `init` 打开的窗口把对话框、侧滑面板和右键菜单绑定到 Treen 根视图。用 GPUI 的 `replace_root` 替换根视图后，旧根的弹层不再显示，待执行的关闭回调失效，旧根也不再处理首次 Tab。通知属于窗口，新根继续挂载 `notification_list` 即可显示尚未到期的通知。

在同一个根视图内切页时，由宿主决定是否保留弹层。需要清空对话框、侧滑面板、右键菜单和通知时，调用 [`clear_overlays(window, cx)`](../crates/ui/src/overlay/layers.rs)。它不会调用旧页面的关闭回调或恢复焦点。自行挂载弹层、未使用 `init` 的宿主也应在切换业务上下文时显式清理。关闭窗口时自动释放该窗口的状态。

### 快捷键优先级

GPUI 先比较匹配的上下文深度，同一深度内优先执行后注册的规则。应用可以在首个窗口打开前禁用普通页面上的 Tab。

```rust
cx.bind_keys([KeyBinding::new("tab", NoAction, Some("TreenWindow"))]);
cx.open_window(options, treen::init(Home::new))
    .detach_and_log_err(cx);
```

此时按 Tab 会保持当前焦点，Shift+Tab 仍可反向移动。对话框等更深的上下文保留自己的按键规则。若要在整个应用中禁用 Tab，把作用域改为 `None`。

[键盘处理](../crates/ui/src/surface/keyboard.rs)首次安装默认规则时，将已有的宿主规则按原顺序放在默认规则之后。只使用 Base 时调用 `treen_base::bind_keys(cx)`。使用 `treen::init` 的窗口会自动安装 Base 默认键位，混用两个入口也只注册一次。后续窗口复用同一张按键表。宿主清空整张表后，下次打开 Treen 窗口时会按同样的顺序重新安装。窗口尚无焦点时，只有当前按键表将 Tab 或 Shift+Tab 解析为 Treen 的遍历动作，组件库才会移动焦点。

## 按钮组

[`ButtonGroup`](../crates/ui/src/button/group.rs) 把相关操作连成一排。每个按钮保留自己的 `on_click`、禁用状态和焦点。Tab 依次访问可用按钮，组本身不占用 Tab 停靠点。需要在多个选项中保留一个选中值时，用 `RadioGroup`。

```rust
use treen::{Button, ButtonGroup, IconName};

ButtonGroup::new()
    .outline()
    .accessibility_label("编辑历史")
    .child(Button::new("undo").icon(IconName::Undo2).label("撤销"))
    .child(Button::new("redo").icon(IconName::Redo2).label("重做"))
```

用 `.children(...)` 批量添加按钮，用 `.axis(Axis::Vertical)` 纵向排列。组上的 `.outline()` 和 `.small()` 统一设置各按钮的描边和尺寸。循环创建多个组时，给每个组设置稳定的 `.id(...)`，组内的按钮 ID 可以在不同组里复用。

把 `button.dropdown_menu(...)` 传给最后一个 `.child(...)` 就能组合出[分体按钮](../examples/gallery/src/pages/button_group.rs)。点击主按钮直接执行操作，点击箭头打开菜单。

## 菜单

按触发方式选择入口。命名沿用 shadcn/ui 的 [Dropdown Menu](https://ui.shadcn.com/docs/components/base/dropdown-menu) 和 [Context Menu](https://ui.shadcn.com/docs/components/base/context-menu)。从 `treen` 根模块导入对应的扩展 trait 和需要的条目即可。

| 入口 | 触发方式 | 普通项 | 子菜单 |
| --- | --- | --- | --- |
| [`DropdownMenu`](../examples/gallery/src/pages/dropdown_menu.rs) | `button.dropdown_menu(...)`，点击按钮或按 Enter、空格、↑、↓ | `DropdownMenuItem` | `DropdownMenuSub` |
| [`ContextMenu`](../examples/gallery/src/pages/context_menu.rs) | `div().context_menu(...)`，右键点击或在焦点位于容器内时按 Shift+F10 | `ContextMenuItem` | `ContextMenuSub` |

```rust
use treen::{Button, DropdownMenu as _, DropdownMenuItem, DropdownMenuSub};

Button::new("more").label("更多").dropdown_menu(move |menu, _, _| {
    menu.item(DropdownMenuItem::new("编辑").action(Edit))
        .item(DropdownMenuSub::new("分享", |menu, _, _| {
            menu.item(DropdownMenuItem::new("复制链接").action(CopyLink))
        }).disabled(!can_share))
})
```

两种入口的条目都是 `treen::menu` 中同一类型的再导出。如果工具栏和右键菜单提供相同的命令，可以像 [Gallery](../examples/gallery/src/pages/menu.rs) 一样只写一个构建函数。原有的 `treen::menu` 导入仍然可用。

```rust
use treen::{Button, ContextMenu as _, DropdownMenu as _, prelude::*};
use treen::menu::{PopupMenu, PopupMenuItem};

fn actions(menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>) -> PopupMenu {
    menu.item(PopupMenuItem::new("编辑").action(Edit))
        .item(PopupMenuItem::new("复制").action(Copy))
}

let toolbar = Button::new("more").label("更多").dropdown_menu(actions);
let row = div().id("row").focusable().tab_stop(true).child("文档").context_menu(actions);
```

| 类型 | 构建与配置 |
| --- | --- |
| `PopupMenu` | `item(entry)` 追加普通项或子菜单，`separator()` 分组，`min_width(width)` 和 `max_height(height)` 设置当前面板的尺寸限制。 |
| `PopupMenuItem` | `new(label)` 显示文字，`element(draw)` 自定义内容。用 `action(action)` 派发 GPUI 命令或 `on_click(handler)` 处理激活，`destructive()` 标记危险操作。 |
| `PopupMenuSub` | `new(label, build)` 或 `element(draw, build)` 创建子菜单。第一个参数定义触发项，第二个参数在每次展开时构建子菜单。空菜单不会展开。 |

普通项和子菜单都支持 `icon(icon)`、`disabled(bool)` 和 `accessibility_label(name)`。禁用的子菜单不会调用构建函数。子菜单只负责展开，编译器会拒绝在它上面调用 `action` 或 `on_click`。

如果已使用开发版的 `PopupMenuItem::new(label).submenu(build)`，请改成 `PopupMenuSub::new(label, build)`。自定义内容使用 `PopupMenuSub::element(draw, build)`。

普通项的 `action` 和 `on_click` 以最后一次设置为准。菜单关闭并恢复焦点后执行一次，取消和禁用均不触发。`on_click` 接受 `FnOnce`，可以直接移交捕获值的所有权。子菜单可反复展开，构建函数使用 `Fn`。

菜单按目标焦点的快捷键上下文显示最高优先级的绑定。自定义按钮和提示可通过 `Kbd::shortcut_for`、`Tooltip::for_action` 查询同一绑定，解绑后省略提示中的按键。

- 指针停留 100 毫秒后展开子菜单，提前移开会取消展开。点击会立即展开。移到禁用项或分隔线上会清除当前选择，Enter 不会误执行上一项。
- 指针斜着移向已展开的子菜单时，途中经过的项不会收起它。300 毫秒内没有到达才改选指针下的项。
- 指向行尾的方向键、Enter 和空格进入子菜单并高亮第一个可用项，另一侧的方向键回到父项。从右向左布局时左右键互换。
- Esc 每次收起最深的一层并回到父项，在根菜单按 Esc 会关闭菜单。Tab 和 Shift+Tab 关闭所有层级，从触发控件继续遍历焦点。子菜单里的命令先关闭整个菜单并恢复焦点，再执行一次。
- 子菜单显示在父项行尾一侧，空间不足时由 GPUI 移到另一侧。每层按窗口高度自动限制可滚动区域，可用 `max_height` 设定更小的上限。键盘选中的项会滚入视口。父项完全滚出视口时，关联的子菜单会收起。
- 所有层级共用根菜单的焦点，辅助技术通过活动后代读取当前项。子菜单沿用父项的无障碍名称。使用自定义内容时，可用 `accessibility_label` 提供名称。

## 窗口句柄

`cx.open_window` 返回 GPUI 的开窗任务。应用可以等待结果并处理错误，也可以调用 `detach_and_log_err(cx)`。需要保存结果时使用 `treen::WindowHandle<Home>`，它是 GPUI 窗口句柄的类型别名。业务视图仍然是 `Entity<Home>`，切换主题不会重建它。

```rust
let home = handle.read(cx)?.content().clone();
```

## 迁移已有应用

应用直接依赖仓库根目录的 [`treen`](../README.md#quick-start)。

将 `use gpui::...` 改为 `use treen::gpui::...`，将 `gpui_platform::application()` 改为 `treen::application()`。其余平台接口通过 `treen::platform` 访问。主题和日期类型分别从 `treen::theme` 和 `treen::chrono` 导入。按需调整[宏路径](#gpui-宏)后，可移除应用已不再直接使用的依赖。

1. 移除应用启动阶段单独安装 Treen 默认主题和组件快捷键的调用。保留宿主选择语言、安装自定义主题和注册业务快捷键的逻辑。
2. 将业务视图构造函数直接传给 `treen::init`。若原先手动调用 `cx.new` 创建页面，改为让闭包返回页面本身。
3. 从页面构造和渲染中移除窗口初始化、背景包裹和手动挂载的弹层。保留页面布局和自定义标题栏。对照 [Gallery 入口](../examples/gallery/src/main.rs)和[页面布局](../examples/gallery/src/shell/mod.rs)。
4. 需要操作业务视图时通过句柄的 `content()` 取得对应实体。仅需激活或关闭窗口时，照常使用 GPUI 的窗口方法。

只绘制自定义形状的原生透明工具窗可以复用 `transparent_surface(window, cx)`。它按当前主题设置排版并保留透明背景，要求宿主已经安装主题。这个样式工具不会安装快捷键或挂载弹层。

### 设置主题

应用启动和切换主题都用 `theme::apply(source, cx)`。直接导入时写 `use treen::apply_theme;`，调用 `apply_theme(source, cx)`。两种写法指向同一个函数。

| 输入 | 调用方式 |
| --- | --- |
| 运行时文件路径 | `theme::apply(Path::new("themes/ocean.json"), cx)?` |
| 已打开的文件 | `theme::apply(file, cx)?` |
| 编译时嵌入的文件 | `theme::apply(include_str!("themes/ocean.json"), cx)?` |
| JSON 字符串 | `theme::apply(json, cx)?` |
| JSON 对象 | `theme::apply(serde_json::json!({ "name": "Ocean", "mode": "dark" }), cx)?` |
| Rust 配置或已经生成的主题 | `theme::apply(config, cx)?` |

字符串始终按 JSON 内容解析。文件路径用 `std::path::Path` 或 `PathBuf` 表示，读取在当前线程同步完成。每次传入一个主题对象。`{}` 使用默认预设。应用自己决定如何保存选择。

Treen 先读取、解析并校验主题。成功后替换当前主题并刷新所有窗口，失败时返回 `theme::ThemeError` 并保留原主题。传入路径时，`ThemeError::File` 会保留路径和具体错误。

修改主题时编辑 `ThemeConfig`。解析后的 `Theme` 只读，组件用 `cx.theme().name()` 和 `cx.theme().appearance()` 读取名称和外观。预览前可用 `let previous = cx.theme().clone();` 保存当前主题，取消预览时调用 `theme::apply(previous, cx)?;`。克隆只增加引用计数，恢复时无需重新解析。

### 主题颜色

在 [浅色](../crates/theme/default.json) 和 [深色](../crates/theme/dark.json) 主题中，`colors` 同时容纳内置颜色和应用自己命名的颜色。可以只写需要覆盖的键。名称区分大小写，点号就是名字的一部分，无需注册或添加前缀。拼写有误的键也会作为自定义名字保留，不会报错。颜色值使用 `#RRGGBB` 或带透明度的 `#RRGGBBAA`。

```json
{
  "colors": {
    "primary": "#1d4ed8",
    "warning": "#facc15",
    "warning-foreground": "#422006",
    "ball.run": "#15803d"
  }
}
```

```rust
use treen::{prelude::*, theme};

fn customize(json: &str, cx: &mut App) -> Result<(), theme::ThemeError> {
    let mut config = theme::ThemeConfig::from_json(json)?;
    config.colors.insert("ball.idle", config.colors.muted);
    theme::apply(config, cx)
}

fn running(cx: &App) -> impl IntoElement {
    let t = cx.theme();
    let ink = t.color("ball.run").unwrap_or(t.success);
    div().text_color(ink).child("Running")
}
```

`color(name)` 返回 `Option<Hsla>`。应用可以自行决定找不到颜色时用什么值。内置颜色也可以按名称读取，例如 `t.color("primary-foreground")` 等于 `Some(t.primary_foreground)`。在 Rust 中可以直接修改 `config.colors.primary`，也可以调用 `config.colors.insert("primary", color)`。使用 JSON 或 `insert` 显式设置的颜色，即使与当前预设相同，切换 `config.mode` 后也会保留。

两套预设各有 39 个内置颜色，沿用 [shadcn/ui Neutral](https://ui.shadcn.com/r/colors/neutral.json) 的命名，保留 `destructive-foreground` 并补充文本选区色，以及成功、警告和信息三组颜色。

| 用途 | 内置键 |
| --- | --- |
| 页面、卡片、浮层 | `background`、`foreground`、`card`、`card-foreground`、`popover`、`popover-foreground` |
| 主操作、次操作、弱化内容、交互强调 | `primary`、`primary-foreground`、`secondary`、`secondary-foreground`、`muted`、`muted-foreground`、`accent`、`accent-foreground` |
| 状态 | `destructive`、`destructive-foreground`、`success`、`success-foreground`、`warning`、`warning-foreground`、`info`、`info-foreground` |
| 边框、输入框、焦点环 | `border`、`input`、`ring` |
| 可复制文本和输入框的选区背景 | `text-selection` |
| 图表 | `chart-1` 到 `chart-5` |
| 侧边栏 | `sidebar`、`sidebar-foreground`、`sidebar-primary`、`sidebar-primary-foreground`、`sidebar-accent`、`sidebar-accent-foreground`、`sidebar-border`、`sidebar-ring` |

四组状态色都用 `-foreground` 指定实心底色上的文字和图标。只改底色时，主题会自动从黑白中选择对比度更高的前景色。默认的 `.destructive()` 按钮使用淡色背景，`.filled(ButtonVariant::Destructive)` 使用实心背景。

预设和自定义状态色都按 [shadcn/ui Base Nova 按钮](https://ui.shadcn.com/r/styles/base-nova/button.json) 的方式计算淡色背景。浅色主题使用底色的 10%，悬停时为 20%。深色主题分别为 20% 和 30%。自绘组件可通过 `t.status(StatusColor::Destructive)` 获取。单个组件需要独立配色时，可使用 `Button::colors` 或 `Badge::custom`。见 [Gallery 的按钮示例](../examples/gallery/src/pages/button.rs)。

### 迁移 `clickable`

从 v0.0.3 升级时，将 `Clickable` 改为 `Pressable`，将 `clickable(id, cx)` 改为 `Pressable::new(id)`。`Pressable` 保留点击、键盘和无障碍行为，不附带样式。需要沿用原来的外观时，显式添加这些样式：

```rust
use treen::{Pressable, focus_ring, gpui::*};

fn row(id: impl Into<ElementId>, cx: &App) -> Pressable {
    let ring = focus_ring(cx);
    Pressable::new(id)
        .flex()
        .items_stretch()
        .justify_start()
        .line_height(phi())
        .cursor_pointer()
        .focus_visible(move |s| s.shadow(ring))
}
```

### 迁移间距和圆角

从 v0.0.2 升级时，按分组更新 Rust 字段名和主题 JSON 键，保留自定义数值。例如，`spacing.md` 改为 `spacing.s12`，`radius.md` 改为 `radius.r8`。控件尺寸 `control.md` 沿用原名。

| v0.0.2 原名 | `tokens.spacing` 新名称 | `tokens.radius` 新名称 |
| --- | --- | --- |
| `xxs` | `s2` | — |
| `xs` | `s4` | — |
| `sm` | `s8` | `r6` |
| `md` | `s12` | `r8` |
| `lg` | `s16` | `r10` |
| `xl` | `s24` | `r14` |
| `xxl` | `s32` | — |

### 主题间距

浅色和深色主题共用[十档间距](../crates/theme/README.md#spacing)。`s` 后的数字表示默认的逻辑像素值。默认按钮的图文间距用 `s6`，输入框的水平内边距用 `s10`，表单分组间距用 `s20`。

设置 `{"tokens":{"spacing":{"s6":7,"s10":11,"s20":22}}}` 后，`cx.theme().space().s6` 读到的就是 7 个逻辑像素。其余七档沿用默认值。

### 主题圆角

浅色和深色主题共用[七档圆角](../crates/theme/README.md#corner-radii)。`r` 后的数字表示默认的逻辑像素值。圆角和间距可以独立设置，例如调整 `r8` 不会影响 `s8`。

通知卡片读取 `cx.theme().radius().r18`。使用 `{"tokens":{"radius":{"r18":20}}}` 可以把通知圆角改为 20 像素，卡片和对话框的 `r14` 仍为 14 像素。

### 主题图标尺寸

用 `let t = cx.theme();` 取得当前主题，通过 `t.icon()` 读取[五档图标尺寸](../crates/theme/README.md#icon-sizes)。例如，搜索图标可以写成 `Icon::new(IconName::Search).size(t.icon().i16)`。

| Rust 写法 | `tokens.icon` 下的 JSON 键 | 默认尺寸 |
| --- | --- | --- |
| `t.icon().i12` | `i12` | 12 px |
| `t.icon().i14` | `i14` | 14 px |
| `t.icon().i16` | `i16` | 16 px |
| `t.icon().i20` | `i20` | 20 px |
| `t.icon().i24` | `i24` | 24 px |

每档都能独立设置。JSON 中写 `{"tokens":{"icon":{"i16":18}}}`，Rust 配置中写 `config.tokens.icon.i16 = px(18.);`。配置值以 16 像素的根字号为基准，必须是有限正数。主题解析时统一换算为 GPUI 的 `Rems`。上例中的 `i16` 在根字号为 16 像素时显示为 18 像素，根字号为 24 像素时显示为 27 像素。

### 切换语言与窗口装饰

用 `treen::set_locale("zh-CN", cx)` 切换语言。语言由进程共享，变化时会刷新当前 GPUI 应用的所有窗口。渲染时取词的组件会显示新语言。宿主预先保存的文案需要自行更新，例如 [Gallery 的搜索框占位符](../examples/gallery/src/shell/navigation.rs)。

在 Linux 上，先检查 `window.window_decorations()`。若返回 `Decorations::Client { .. }`，可在相对定位的页面根容器上挂载 `treen::title_bar(px(0.), window, cx)`，仅在返回 `Some` 时为内容留出 `treen::TITLE_BAR_HEIGHT`。全屏时标题栏隐藏。这个关闭按钮直接移除窗口，需要保存确认的应用应自行处理关闭操作。Windows 使用原生标题栏时无需再挂载该组件。

## 业务交互

| 任务 | 参考 |
| --- | --- |
| 判断何时保存状态 | [回调与回填](#回调与回填) · [列表中的交互控件](#列表中的交互控件) |
| 处理表单输入 | [校验与只读](#表单和只读输入) · [选项刷新](#自定义选项和异步刷新) · [日期和日期范围](#日期和日期范围) |
| 管理焦点与无障碍 | [键盘与焦点](#键盘与焦点) · [可访问名称](#可访问名称和层级) · [动态标签页](#动态标签页) |
| 排版和导航 | [表格排序](#按业务字段排序) · [容器宽度](#按容器宽度排版) · [弹层定位](#跟随触发器的弹层) · [侧边栏](#侧边栏导航) · [分栏、折叠和滑块](#分栏折叠和滑块) |

### 回调与回填

受控组件通过回调请求更新。应用保存接受的值，调用 `cx.notify()`，并在下次渲染时传回新值。程序回填不会再次触发下表中的用户操作回调。

| 控件 | 回调 | 触发条件和参数 |
| --- | --- | --- |
| Checkbox、Switch | `on_change` | 用户激活时给出建议值。混合态的复选框请求选中。 |
| 单个 Radio | `on_click` | 请求选中时传入 `&true`。单选项不会请求取消选中。 |
| RadioGroup | `on_change` | 选择另一个可用项时提交 ID。配置组回调后不再执行逐项回调。 |
| TabBar、Stepper | `on_select` | 激活时提交从 0 开始的索引，允许重选。TabBar 默认手动确认，启用 `activate_on_focus(true)` 后键盘导航也可切换。 |
| Pagination | `on_page_change` | 请求不同的有效页，页码从 1 开始。 |
| Collapsible | `on_open_change` | 激活标题时请求切换展开状态。 |
| Accordion | `on_change` | 展开项变化时，按显示顺序给出展开项的键。 |
| Slider | `on_change` | 调整时给出预览值。单值为 `&f64`，区间为 `&[f64; 2]`。 |
| Slider | `on_commit` | 拖动正常结束，或键盘、辅助操作完成一次有效编辑时提交。取消拖动不会提交。 |
| SelectState 单选 | `on_confirm` | 菜单关闭后给出确认值，允许再次确认同一项。 |
| SelectState 多选 | `on_change`、`on_change_in` | 每次切换后给出按菜单顺序排列的完整结果。需要访问窗口时用 `on_change_in`。 |
| Calendar、DatePicker | `on_select` | 确认完整日期或区间时触发。只选定起点、切月或移动焦点时不会提交。 |
| DatePicker | `on_clear` | 点击清空按钮或用键盘激活时触发。页面将值设为 `None` 并刷新视图，日期框恢复占位文本。 |

`SelectState` 单选也可以使用 `on_change` 或 `on_change_in`，此时收到只含一个值的切片。搜索和异步加载见[选项刷新](#自定义选项和异步刷新)。

重复设置 `Checkbox::on_change`、`TabBar::on_select` 或 `Slider::on_commit` 时，最后一次设置生效。`Button::on_click` 支持多个监听器，按注册顺序执行。

### 列表中的交互控件

循环创建控件时，用业务标识作为行或卡片的 `.id(...)`。排序或修改文案时保持标识不变，焦点和交互状态才能跟随原来的项目。

[可点击卡片](../crates/ui/src/card/mod.rs)的 `.action(...)`、`.footer(...)` 和正文里的 `Button` 都能独立操作。正文中的自定义控件如果需要独占点击，可在鼠标左键按下时调用 `window.prevent_default()`，防止同时打开卡片。

### 可访问名称和层级

常驻 Alert 使用 Status 角色，默认关闭自动播报。确实需要立即提示时使用 `Alert::error(id, message).announce()`，这会设置 Alert 角色并请求立即播报。通知列表中的消息以 Status 提供完整标题和正文，请求礼貌播报，退出时关闭自动播报。表格在 `set_loading` 或 `table::skeleton` 占位期间统一标记忙碌并提供本地化描述，单条骨架线保持装饰性。

用 `Typography::heading("report", 2, "报表")` 创建有名称的文档标题。`h1` 到 `h4` 仅设置样式，适合已有可访问名称的面板。Accordion 的 `heading_level` 默认是 3。头像传 `accessible_image(id, label)` 后作为图片读出，旁边已有姓名时可保持装饰性。

按下 Field 的普通文本标签时，焦点移到字段内首个已登记且可用的控件。输入框、选择器、单选框、复选框、开关和滑块都支持这项关联。单选组聚焦当前的 Tab 停靠项，区间滑块聚焦下限滑块。按下标签不会改变控件的值。自定义标签保留自身交互。

Switch 的 `label` 可点击，显式 `accessibility_label` 优先。Popover、Progress 和 ProgressCircle 可通过 `accessibility_label` 指明面板和任务名称。列表循环里的 DescriptionList 用 `id` 区分同一调用位置的多个实例。

### 紧凑尺寸和分隔线

`Switch::new("sync").small()` 的轨道是 24 × 14 像素，滑块直径为 12 像素。默认轨道是 32 × 18.4 像素，滑块直径为 16 像素。GPUI 绘制时会按屏幕缩放比例取整。

导入 `treen::Sizable` 后，`Avatar::new().small()`、`Avatar::new()` 和 `Avatar::new().large()` 在默认字号下的直径分别为 24、32 和 40 像素。用 `.size(px(56.))` 自定义尺寸。

图标用 `Icon::new(IconName::Calendar).size(cx.theme().icon().i20)` 跟随[主题图标尺寸](#主题图标尺寸)。`.xsmall()`、`.small()`、`.with_size(Size::Medium)`、`.large()` 分别读取 `i12`、`i14`、`i16`、`i24`。未指定尺寸时继承周围的文字大小。GPUI 的 `.size_5()` 仍为 1.25 rem，独立于主题的 `i20`。需要固定 20 像素时用 `.with_size(px(20.))`。

`Separator::horizontal()` 撑满父容器的宽度，`Separator::vertical()` 撑满父容器的高度。两种分隔线的粗细都是 1 像素。竖线放在有明确高度的横排容器里，例如 `h_flex().h_6().child(Separator::vertical())`。

### 表单和只读输入

#### 数字与多行输入

`Input` 和 `NumberInput` 共用 `InputState`。用 `InputState::new(window, cx).placeholder("请输入数量")` 设置空值提示。多行输入用 `TextareaState::placeholder`。运行时可以调用 `set_placeholder(text, window, cx)` 更新提示，已有内容和选区都会保留。见[数字输入框示例](../examples/gallery/src/pages/number_input.rs)。

数字框用 `InputState::numeric_value()` 读取最近已提交的有限数字。空文本和 `-`、`.`、`-.` 等未完成输入返回 `None`，可用 `value()` 读取原文。运行中可调用 `set_min(Some(1.), window, cx)`、`set_max(Some(10.), window, cx)` 和 `set_step(0.25, window, cx)`。传入 `None` 清除对应边界。非法参数保留旧设置。设置本身不会改写输入或触发 `Change`，步进与失焦时应用边界。数字框按当前值增减，Slider 按最小值起算的刻度吸附。

默认主题下，Input 高 32 像素，Textarea 默认显示两行，最小高度 64 像素。两者的默认圆角都是 10 像素。可用 `TextareaState::new(window, cx).rows(4)` 指定显示行数，内容溢出后在编辑框内滚动。

多行输入默认使用 Enter、Shift+Enter 和平台提交组合键换行。`TextareaState::new(window, cx).submit_on_secondary_enter(true)` 让 macOS 的 Cmd+Enter、其他平台的 Ctrl+Enter 发出 `InputEvent::PressEnter { secondary: true, shift: false }`。该操作不插入新行，输入法组合中、只读或禁用时不提交。

#### 校验与只读

将字段的 `Option<SharedString>` 传给 `form_field("项目名称", Input::new(&self.name)).error(error)`。同一条错误信息会更新标签、控件边框、辅助说明和无障碍校验状态。传入 `None` 清除错误。单独使用的控件仍可调用 `.invalid(true)`。见[提交、失败与重试](../examples/gallery/src/pages/form/example.rs)。

`read_only(&self.username)` 和 `Input::new(&self.username).read_only(true)` 都允许聚焦、选中和复制普通文本，阻止输入、粘贴、剪切和撤销。页面仍可通过输入状态更新显示值。敏感字段继续禁止复制。需要完全关闭交互时用 `.disabled(true)`。

### 卡片分区

`Card` 参考 [shadcn Card](https://ui.shadcn.com/docs/components/base/card#size)，提供默认和小号两档。默认主题下，`Card::new()` 的内边距、分区间距和标题字号均为 16 像素。`.small()` 将内边距和分区间距改为 12 像素，标题字号改为 14 像素。正文、说明和操作按钮的字号保持不变。

用 `.spacing(px(24.))` 同时调整内边距和分区间距，保留所选尺寸的标题字号。它可以和 `.small()` 按任意顺序组合。显式设置的 `.p(...)` 和 `.gap(...)` 分别优先于这两项间距。

`Card` 的 `.title(...)`、`.description(...)` 和 `.action(...)` 共用标题栏，所有 `.child(...)` 共用正文，`.footer(...)` 单独占一行。用 `.header_style(...)`、`.content_style(...)` 和 `.footer_style(...)` 分别覆盖这些区域的 GPUI 样式。卡片上的 `.p(...)` 设置整体留白，分区样式优先。多次设置同一区域时，后一次只覆盖改动的属性。

卡片默认保留自身尺寸，放进纵向滚动列表时不会被压扁。需要允许父容器压缩卡片时，显式设置 `.flex_shrink_1()`。给卡片指定高度后，正文自动占用标题栏、页脚和分区间距以外的可用空间。

卡片上的 `.flex_row()` 和 `.items_center()` 排列的是标题栏、正文和页脚。要让正文里的多个子元素横排并垂直居中，用 `.content_style(|s| s.flex_row().items_center())`。

正文里的滚动区域需要靠右时，用 `.content_style(|s| s.pr_0())` 保留左侧留白。左右都要贴边时用 `.content_style(|s| s.px_0())`。分区之间的距离由卡片的 `.gap(...)` 控制。Gallery 的[分区示例](../examples/gallery/src/pages/card.rs)用 `.gap_0()` 让表格紧贴分隔线。

卡片默认绘制 1 像素外描边，不占内容宽度。设置 `.border_1()` 可换成实边框。页脚与卡片共用背景，和正文之间只留分区间距。标题栏的下边框按需添加，可用 `.pb(...)` 调整标题与分隔线的间距。

### 表格与分页

`Table` 和 `DataTable` 默认透出父容器的背景。表头、行和列由表格管理。外框、标题、筛选条件和分页由页面组合。直接显示表格时，用 `Table::new()` 构造固定表格，或用 `table::view(&rows)` 显示数据表格。

需要卡片时，直接把表格传给 `Card`，把页面已配置的 `Pagination` 放到页脚。`DataTable` 的数据行自带下边框，页脚只需设置内边距。下面的例子让总数靠左、分页靠右。

```rust
use treen::{Card, h_flex, prelude::*, table};

Card::new()
    .gap_0()
    .title("文件")
    .header_style(|s| s.border_b_1())
    .content_style(|s| s.px_0())
    .child(table::view(&rows))
    .footer(h_flex().w_full().justify_between().child("共 42 项").child(pager))
    .footer_style(|s| s.py_2())
```

`.content_style(|s| s.px_0())` 只清除卡片正文的左右留白。首列文字与标题是否对齐，还取决于表格自己的留白。

- 固定表格的 `TableHead` 默认高 40 像素，左右各留 `space.s8`。`TableCell` 四周默认留出 `space.s8`。`table::row()` 随单元格内容确定行高，可用 `.min_h(...)` 指定最小高度。可给首列的表头和单元格设置相同的 `.pl(...)`，见 [Gallery 卡片示例](../examples/gallery/src/pages/card.rs)。
- `DataTable` 的 `Embedded` 和 `Fit` 模式使用 `space.s8` 作为单元格的左右内边距。`Paged` 模式在表格两侧各留出 `space.s8`，单元格内部再留出 `space.s12`。需要对齐时，可通过 `.header_style(...)` 调整标题栏的内边距。

### 按业务字段排序

为每个可排序列指定唯一的 `.sortable_by(Sort::Size)`，用 `table::new_with_ids` 构造 `DataTable<File, Sort>`。排序键可以是实现了 `Clone + PartialEq` 的业务枚举或字符串。`on_sort` 直接把键交给页面，`set_sort` 接受相同的键和方向，调整列顺序或翻译表头不会影响回调。已有的 `table::new` 和 `.sortable()` 仍可按列位置工作。

[异步表格](../examples/gallery/src/pages/table/example.rs)用 `next_sort` 切换降序、升序和默认顺序。页面负责查询和翻页，发起新请求时替换之前的任务，避免旧结果覆盖新查询。

通过 `set_viewport` 选择表格布局。短表随页面排版用 `Embedded`，固定表头并滚动数据行用 `Fit`，让表头和数据行一起滚动用 `Paged`。分页控件放在滚动区外。用 `set_row_id` 提供唯一且稳定的业务键，刷新或排序后键盘焦点能跟随原记录。已注册 `on_row_click` 的表格占一个 Tab 停靠点。方向键、Home 和 End 只移动活动行，Enter、空格或单击才激活。加载中和旧数据上的事件不会提交。

### 按容器宽度排版

当父级能确定视口的宽高时，用 GPUI `container_query` 在当前帧按可用尺寸构造内容。[分页表格](../crates/ui/src/table/data_table/view.rs)用这个接口计算固定列。

如果子元素需要撑开父级高度，把 [`measure(&self.room, cx)`](../crates/ui/src/layout/measure.rs) 作为 `.relative()` 容器的子元素，和内容放在同一层。宿主为每个容器保存一份 `Rc<Cell<Pixels>>`。首次渲染先按未知宽度布局，之后读取 `self.room.get()`。实测宽度按逻辑像素取整，只有结果改变才通知视图重绘。

### 容器与对话框宽度

`treen::theme::CONTAINER_SM` 和 `CONTAINER_XS` 分别为 24 rem 和 20 rem。默认字号下对应 384 和 320 个逻辑像素。用 `div().w_full().max_w(CONTAINER_SM)` 表示随父容器收窄、最大宽度为 24 rem，等价于 GPUI 的 `.w_full().max_w_96()`。

弹层默认宽度参考 [shadcn/ui Base Nova](https://github.com/shadcn-ui/ui/blob/main/apps/v4/registry/styles/style-nova.css)。断点和百分比以整个窗口的宽度为准，包含侧栏。默认字号下，40 rem 对应 640 个逻辑像素。

| 组件 | 窗口宽度小于 40 rem | 窗口宽度达到 40 rem |
| --- | --- | --- |
| `Dialog`、弹窗形式的 `Command` | 窗口宽度减去 2 rem | 24 rem |
| `AlertDialog` | 占满窗口宽度，最大 20 rem | 24 rem |
| `AlertDialog` 小号 | 占满窗口宽度，最大 20 rem | 20 rem |
| 左侧、右侧 `Sheet` | 窗口宽度的 75% | 24 rem |
| 顶部、底部 `Sheet` | 整个窗口宽度 | 整个窗口宽度 |

`Sheet` 默认从右侧打开。用 `.side(SheetSide::Left)`、`.side(SheetSide::Top)` 或 `.side(SheetSide::Bottom)` 改变方向。上下两侧的面板根据内容确定高度，支持 `.h(...)`。面板保留窗口自绘标题栏，正文过长时单独滚动。

`Sheet` 的标题、正文和底栏默认左右各留 16 px。标题上方和底栏下方也各留 16 px。没有标题时，正文默认贴顶。没有底栏时，左右面板的正文可以滚动到底边，上下面板仍保留 16 px 底部内边距。用 `.p(...)`、`.px(...)`、`.pt(...)` 等方法覆盖对应的内边距。`.p_0()` 让正文贴到面板边缘。

相邻分区之间默认留 32 px。`.gap(...)` 直接设置这段距离。例如，`.p(px(32.)).gap(px(12.))` 让内容距面板边缘 32 px，标题和正文之间只留 12 px。`.gap_0()` 让相邻分区贴合。关闭按钮与标题首行垂直居中，标题右侧至少为它留出 32 px，使用百分比内边距时也一样。

`DialogFooter` 和确认框底栏与对话框共用背景，和正文之间只留分区间距。窄窗口下，按钮反向纵排，确认操作在上方。宽窗口下，按钮靠右横排。`AlertDialog` 调用 `.small()` 后，标题居中，两个操作按钮始终等宽并排。

四种组件都通过 GPUI 的 `Styled` 指定宽度。用 `.w(px(520.))` 指定逻辑像素，用 `.w(CONTAINER_SM)` 跟随根字号，用 `.w(relative(0.5))` 占窗口的一半。指定宽度会覆盖默认值，仍受可用宽度限制。`AlertDialog` 显式设置 `.w(...)` 后，与普通 `Dialog` 一样，默认在左右各留至少 1 rem。命令弹窗可写成 `Command::new(&state).w(px(520.)).open(window, cx)`。内嵌 `Command` 的百分比宽度相对父容器计算。

单独设置 `.max_w(...)` 只替换宽度上限。普通弹窗在窄窗下的默认上限包含两侧留白，替换后可能贴边。要随窗口变化并设定新的最大宽度，可组合 `.w_full().max_w(CONTAINER_SM)`。

`Dialog`、`AlertDialog` 和命令弹窗共用 1 个逻辑像素的外描边，颜色取主题前景色的 10% 不透明度。描边叠在遮罩上，不占面板的内容宽度。内嵌的 `Command` 由调用方决定是否加边框，例如 `.border_1()`。

通知始终显示在窗口最上层，覆盖 `Sheet`、对话框和遮罩。面板的开合、宽度或底栏都不改变通知的位置。默认靠窗口右下角，边距 16 像素，最大宽度 384 像素。窗口宽度小于 40 rem 时，默认在底部水平居中。

用 `set_notification_position` 设置此窗口后续通知的默认位置，传 `None` 恢复自适应。单条通知的 `.position(...)` 优先。可选 `TopLeft`、`TopCenter`、`TopRight`、`Center`、`BottomLeft`、`BottomCenter` 和 `BottomRight`。各位置独立堆叠，顶部向下展开，底部向上展开。

```rust
use treen::{Notification, NotificationPosition, push_notification, set_notification_position};

set_notification_position(window, NotificationPosition::TopRight, cx);
push_notification(window, Notification::success("更改已保存"), cx);
push_notification(window, Notification::info("同步完成").position(NotificationPosition::Center), cx);
```

焦点进入通知列表时暂停自动关闭。按 Esc 关闭最新一条，仍有其他通知时焦点留在列表内。关闭最后一条时，焦点回到进入列表前的控件。原控件已移除时清空焦点。用户已移到别处时，关闭通知保留当前焦点。

### 跟随触发器的弹层

DropdownMenu、Select、Popover 和 DatePicker 使用本帧的触发器边界定位。GPUI 预绘制时确定位置并安排延迟绘制，面板跟随滚动和尺寸变化。Popover 默认在触发器下方居中，宽 18 rem，窄窗会自动收窄。下拉菜单默认跟随触发器宽度，最小 8 rem，子菜单最小 96 像素。右键菜单及其子菜单、Select 下拉面板的默认最小宽度为 9 rem。Popover 的 `content` 闭包在面板展开且触发器完成布局后执行，闭包里的 `state.bounds()` 可读取这次布局结果。`on_open_change` 仍只报告用户的开关请求。

直接使用 Base 时，`PopoverState::host_with_panel` 和 `date_picker::DatePicker::host_with_panel` 把第一个子元素作为触发器，向预绘制回调传入边界和带焦点、关闭行为的面板。自定义视图可参照 [UI 定位代码](../crates/ui/src/overlay/popup.rs)在回调中安排绘制。原有的 `DatePicker::host` 和 `panel` 可继续分别调用，构建时只能读取上一次完成的布局。

### 悬停提示

在 `treen::init` 创建的窗口里，`Button`、`Checkbox`、`Radio` 和 `Switch` 直接用 `.tooltip("…")` 设置文字。首次悬停默认等待 500 毫秒。提示已经出现时，移到相邻控件会直接切换文案。经过控件间的小空隙时最多保留 300 毫秒，离开超过这段时间后恢复首次延迟。不同窗口各自计时。

```rust
use std::time::Duration;
use treen::{Button, Checkbox, gpui::{Anchor, StatefulInteractiveElement}};

let open = Button::new("open").label("打开")
    .tooltip("打开最近的文档")
    .tooltip_placement(Anchor::BottomCenter)
    .tooltip_show_delay(Duration::from_millis(250));
let sync = Checkbox::new("sync").label("同步").tooltip("保存后自动同步更改");
```

宿主可以通过 `cx.set_global(treen::TooltipDefaults { show_delay: Duration::from_millis(250), ..Default::default() })` 修改全局默认值。将 `grace_period` 设为 `Duration::ZERO` 后，每次移入都会重新等待。将 `move_transition` 设为 `false` 后，位置和宽度直接切换。按钮、复选框、单选框和开关均可用 `.tooltip_show_delay(...)` 覆盖首次延迟。键盘聚焦始终立即显示。

按钮的文字提示和自定义提示默认显示在上方。用 `.tooltip_placement(...)` 指定首选方向，空间不足时由 GPUI 调整。开启减少动态效果后，文字提示的位置和宽度直接切换。父子控件都有提示时，优先显示指针下最内层控件的提示，父控件仍能收到鼠标移动事件。

用 `Tooltip::element` 自定义内容，用 `Tooltip::for_action` 显示当前快捷键，接 `.description("…")` 补充说明。自定义视图在首次显示时创建。用 `Pressable::tooltip_with_key` 传入内容键，键改变时就会重建当前显示的悬停或键盘提示。

`Link::new("docs").href(url).label("文档").preview_url(true)` 在悬停或聚焦时显示目标地址，不访问网络。Treen 窗口里的 `Pressable` 和按钮共用悬停计时。文字、快捷键和自定义提示之间连续切换时，无须重新等待。直接调用普通 GPUI `div` 的 `.tooltip(...)` 或未安装 Treen 根视图时，沿用 GPUI 的悬停计时。

### 键盘与焦点

给上述四种控件、`Pressable` 和折叠侧栏项设置提示后，键盘聚焦时立即显示提示。按 Esc 先收起提示，焦点留在触发器上，再按 Esc 交给外层弹窗。

普通菜单和非搜索 Select 打开后，连续输入文字按前缀定位，重复首字母循环匹配，间隔达到 500ms 后重新匹配。输入文字只移动高亮，不触发选择回调。按 Enter 或空格确认当前项、点击选项或使用辅助技术激活时，按原有规则执行命令或报告选择。禁用的命令和分隔线会跳过。开启搜索的 Select 继续由编辑框接收输入。

宿主用 `LayoutDirection::Rtl.set_global(cx)` 切换逻辑方向。标签和横向单选组随方向调整视觉排列，左右键移动到对应一侧。Home、End 和回调中的索引仍按传入顺序解释。上下键和分隔条的物理移动方向保持不变。

树的 `active_index()` 指向当前可见的活动项，`selected_index()` 表示业务选择。折叠父项后两者可能不同。按 Shift+F10 打开当前活动行的上下文菜单。键盘打开菜单时高亮首个可用项，可直接按 Enter 确认。右键打开时由指针位置决定高亮项。

`Input`、`NumberInput` 和 `Textarea` 获得焦点后，可用 Shift+F10 在插入点打开编辑菜单。只读字段允许复制和全选。密码字段即使已显示明文也禁止复制和剪切。输入法正在组词时，Shift+F10 不会打开编辑器或外层容器的菜单。

### 动态标签页

固定顺序的纯文字标签可以直接传字符串。需要图标、计数、禁用或稳定 ID 时，再传 `Tab`。单个标签可以用 `.child("通用")`，也可以继续追加 `.child(Tab::new().label("权限").disabled(true))`。

```rust
use treen::TabBar;

TabBar::new("settings")
    .children(["通用", "权限"])
    .panel(|index, _, _| ["项目设置", "仅团队成员可见"][index])
```

`TabBar` 默认使用分段样式。用 `with_variant(TabVariant::Underline)` 切换整栏外观。可选值为 `Segmented`（分段）、`Underline`（下划线）、`Pill`（胶囊）、`Outline`（描边）、`Plain`（纯文字）和 `Folder`（文件夹）。所有样式共用相同的键盘操作、焦点和无障碍语义。

```rust
use treen::gpui::Axis;
use treen::{IconName, Tab, TabBar};

TabBar::new("settings")
    .accessibility_label("设置")
    .axis(Axis::Vertical)
    .child(Tab::new().icon(IconName::Settings).label("通用"))
    .child(Tab::new().icon(IconName::Lock).label("权限"))
    .panel(|index, _, _| ["项目设置", "仅团队成员可见"][index])
```

用 `.panel(...)` 组合内容面板。横向时面板在下方，纵向时在侧边。只构建选中面板，切换后卸载旧面板。需要保留表单草稿时，把状态存在宿主。给仅含图标的标签设置 `Tab::accessibility_label`，面板会沿用标签的可访问名称。

带面板时默认选中第一项可用标签。`.default_selected_index(i)` 指定初始项，标签栏在挂载期间自行保存选择。需要由宿主控制时使用 `.selected_id(...)` 或 `.selected_index(...)`，找不到指定项时不显示面板。单独使用标签栏时，未指定选择策略就没有选中项。

横向用左右键，纵向用上下键。Home 和 End 定位到首尾可用项。方向键默认循环，用 `.loop_focus(false)` 在边缘停止。默认按回车或空格确认，适合会发起请求的页面。内容可即时显示时，可以启用 `.activate_on_focus(true)`。Tab 键从标签栏进入当前面板，Shift+Tab 返回。禁用项不参与导航。

在横向工具栏里，标签默认按内容取宽，空间不足时可横向滚动。`Tab::count(12)` 只添加计数，`count(None)` 表示尚未加载。数字不预留位数，内容变宽时后续标签会随之移动。切换选中项不会改变标签宽度。缩窗、计数返回和普通重绘保留滚动位置，当前选中项可能暂时移出视口。进入标签栏或切换目标时，由 GPUI 将焦点项或选中项滚入视口。

需要等宽标签时，用 GPUI 的 `.w_full()` 占满整行，或用 `.w(px(360.))` 指定整栏宽度。每个标签在自己的空间内居中，计数变化时相邻标签和尾部控件的位置保持稳定。空间不足时文字会省略，读屏仍能读到完整计数。

会前插、删除或重排的标签页使用稳定的 `Tab::new().id(project_id).label(name)`，同一标签栏内每个 ID 唯一。不要用翻译后的名称或当前位置作键。焦点跟随原标签，当前标签消失或禁用后，焦点优先回到可用的选中项，再选第一项可用的标签。静态标签仍可省略 ID。宿主可提供 `selected_id` 或按当前顺序提供 `selected_index`，激活时收到当前索引。见[标签页示例](../examples/gallery/src/pages/tabs.rs)。

### 虚拟列表定位

每个视口持有一个 [`VirtualList`](../crates/base/src/scroll/virtual_list.rs)。行高相同时使用 `VirtualList::uniform()`，行高可变时传入预估行高，例如 `VirtualList::measured(px(44.))`。调用 `scroll_to_item`、`reveal` 或 `scroll_to_bottom` 后，列表在下一次预绘制时根据实际行数处理最后一个请求，索引从 0 开始。无效索引会被忽略。单独构造或测量后丢弃的列表不会消耗请求，也不会改变原视口的位置。

### 自定义选项和异步刷新

`Select` 关闭时，如果焦点还在选项列表或搜索框中，就把焦点交还给触发器。用户已移到其他控件时，焦点保持原位。禁用打开的选择器会收起列表，跳过焦点恢复。

为选项实现 `SelectableItem`，用稳定且唯一的值标识它。单选用 `SelectState::with_selected_value(items, Some(&id), cx)`，多选用 `SelectState::with_selected_values(items, &ids, cx)`。初始化只选中能在列表中找到的值。只有已保存的选项时，可以先用这些选项初始化，再加载其余数据。见[异步回填](../examples/gallery/src/pages/select/example.rs)。

搜索首次输入非空查询时准备小写标签，后续查询复用。标签或语言变更后通过 `set_items` 刷新。大量多选值已经存为 `HashSet` 时可用 `with_selected_set` 或 `set_selected_set`，结果仍遵循菜单顺序。普通切片接口继续支持只实现 `PartialEq` 的值。

单选模式下，`selected_indices`、`set_selected_values` 和从多选切回 `multiple(false)` 都只保留菜单顺序中的第一项匹配值。保留的缺失项排在菜单项之后。批量预选多个索引时应先调用 `.multiple(true)`。

在原有状态上调用 `set_items` 会保留搜索内容和已有的高亮，尽量保留滚动位置。高亮项按值匹配，消失时选取邻近行。菜单关闭且尚无高亮时，刷新不会自动高亮第一项。打开菜单时，按菜单顺序高亮第一个已选项。菜单中没有已选项时，高亮首行。刷新和主动回填不会触发用户选择事件。`.missing_selection(...)` 控制已选值缺失时的行为。

| 策略 | 刷新结果缺少已选项时 |
| --- | --- |
| `MissingSelection::Clear` | 默认清除 |
| `MissingSelection::Retain` | 保留值和最后一次展示内容，菜单只显示本次返回的选项 |
| `MissingSelection::KeepInMenu` | 将缺失的已选项追加到菜单，用户可以取消选择。下次刷新时移除已取消且仍缺失的项 |

选项重新出现时使用最新的标签和展示内容。

### 命令面板

`CommandState` 保存命令、查询和高亮，在视图里创建一次。`Command::new(&state)` 把搜索框和列表内嵌到页面，`open_command(&state, window, cx)` 以对话框打开。宿主可以自行把 `open_command` 绑定到 Cmd-K 等快捷键。在同一窗口重复打开同一份状态时，会返回已有的 `OverlayId`，保留查询和高亮。关闭后再次打开才会清空查询。见[命令面板示例](../examples/gallery/src/pages/command.rs)。

```rust
let groups = vec![
    CommandGroup::new("项目")
        .item(CommandItem::new("新建项目").icon(IconName::Plus).on_select(|window, cx| { /* … */ }))
        .item(CommandItem::new("文件").keywords(["docs"])),
];
let command = cx.new(|cx| CommandState::new(groups, window, cx));
```

内嵌的 `Command` 填满父容器的可用宽度。列表高度随匹配结果变化，默认上限为 18 rem，可用 `.max_height(...)` 调整。弹窗的顶部默认位于窗口高度的三分之一处，高度不足时向上移动。筛选时搜索框保持原位。分组底部的 4 像素留白和组间的 1 像素分隔线随列表一起滚动。筛选后的第一组上方不绘制分隔线。Gallery 的「可滚动列表」示例包含 5 组共 23 条命令，可以切换语言检查图标和快捷键。

查询不区分大小写，按空格拆成多个词，每个词都要出现在标签或 `keywords` 中。结果保持原有顺序，没有匹配项的分组连同标题一起隐藏。`.disabled(true)` 的命令仍然显示，但不能高亮或执行。`.shortcut(...)` 只在行尾显示按键，不注册绑定。

上下键在可用命令之间循环，回车执行高亮的命令，点击则执行指针下的命令。键盘焦点留在搜索框，读屏软件可以跟随高亮项。输入法组字期间，这些按键留给输入法。命令或语言变更后调用 `set_groups` 刷新，查询会保留，列表滚动到第一条匹配且可用的命令。刷新前按下、刷新后才松开的鼠标不会触发新命令。

对话框先关闭，将焦点还给打开面板前的控件，再调用命令的 `on_select`。因此回调可以用 `window.dispatch_action` 向原来的编辑器发送操作。Esc 和点击遮罩只关闭面板。内嵌时可以用 `Command::on_select` 在执行命令前收起外层弹层。

### 图表

九种按行构造的图表接收宿主自己的行数据，用闭包从每一行读取标签和数值。闭包在构造时执行一次，绘制时使用已提取的标识、标签、数值和填充样式。可以直接传入数组、迭代器或借用的切片，如 `&self.days`。构造器暂存行或行引用，转成 GPUI 元素时释放它们，只保留绘图需要的数据。见[图表示例](../examples/gallery/src/pages/chart.rs)。

内置整数和浮点数都可以直接传入，包括 `usize` 和 `u64`。布局使用 `f64`，大整数和定点数可先在源类型中作差，再用 `number_format` 读取还原后的值。自定义数值类型可以实现 `ChartValue`，也可以在取值闭包里转成 `f64`。之前只实现了 `Into<f64>` 的自定义类型需要选择其中一种写法。

对于按有限横坐标非递减排序的切片，柱图、折线、面积、散点和 K 线可以用 `new_visible(id, &rows, (lo, hi), x)`。区间两端都包含在内，重复坐标保留原始顺序。组件用二分查找定位区间，横坐标闭包可能多次读取同一个样本，应返回稳定的值。构造器只提取可见行和两侧各至多两个邻点，曲线可以延伸到裁剪边界。原始行号继续用于选中、点击、提示、刻度下标和柱子回调。数据无序或有无效横坐标时使用 `new(...).x_value(...)`。

```rust
use treen::BarChart;

let chart = BarChart::new_visible("hours", &rows, viewport.range(cx), |r| r.day)
    .viewport(&viewport)
    .row_id(|r| r.id)
    .label(|r| r.name.clone())
    .series("时长", |r| r.hours)
    .bar_label_by_row(|r| r.is_peak, |peak, _, v| {
        if *peak { format!("{v} h") } else { String::new() }
    });
```

联动时让构造器跟随视口重建。固定范围直接传入两个端点即可。自定义的取值范围如需变化，请用新范围重新构造，已裁掉的行不会留在组件中。行式移动平均沿用当前视口内的计算方式。需要把区间外的历史也计入均线时，使用 `ChartLayer::moving_average`。

封装图表时建议返回 `impl IntoElement`。如果数据在函数内创建，又想借用这些数据，请在返回前调用 `.into_any_element()` 或把图表放进父容器。显式声明了 `ViewElement<BarChart<Row>>` 的代码需要改用 `impl IntoElement` 或关联类型 `<BarChart<Row> as IntoElement>::Element`，因为转换后的元素已去掉原始行类型。

运行 `cargo run -p treen-gallery -- Chart`，展开首张图下方的「图表 API 速查」，可以按类型查看十种图表、`ChartData`、`ChartLayer`、`ChartViewport`、`ChartView`、`ChartFill` 和 `ChartValue` 的[公开方法与提示框字段](../examples/gallery/src/pages/chart/api.rs)。每个示例的「代码」页都包含示例数据。

#### 图表标识和表格小图

固定位置的图表可用 `BarChart::auto(rows)`、`LayerChart::auto()` 等构造器，以调用处的文件、行号和列号生成标识。循环里同一处调用的图按作用域和出现次序区分。行会重排时，建议为每行设置稳定的 GPUI 父标识或显式传入图表标识。自定义构造函数也要传递调用位置时，给它加上 `#[track_caller]`。

`new(id, data)` 的标识在 GPUI 父元素的作用域内有效。不同表格行已有独立的父标识时，可以复用相同的局部名称。同一作用域内重复的图表标识按出现次序分开，调试构建会在发现冲突时提示。需要在排序、插入后保留交互状态时，给每张图稳定的业务标识。图表标识决定使用哪份焦点和光标，`.row_id(...)` 决定光标跟随哪条数据。

九种按行构造的图都可以用 `new_static(data)` 省去标识，例如 `LineChart::new_static(data)` 和 `SegmentedBar::new_static(data)`。静态图不保留光标、动画或路径，也不参与 Tab 遍历、悬停和激活。静态直角坐标图默认关闭坐标轴、网格和图例，仍可逐项开启。表格已读出文字时，小图可以只作装饰。独立使用时可传入 `.accessibility_label(...)`，同名图片请放在各自有标识的父元素下。

```rust
use treen::{SegmentedBar, gpui::{Styled, px}};

let track = SegmentedBar::new_static([6.4, 0.0])
    .value(|v| *v)
    .capacity(7000.)
    .min_length(px(2.))
    .segment_gap(px(2.))
    .target_tick(5600.)
    .h(px(12.));
```

一组分段条共用同一个 `.capacity(...)` 即可对齐刻度。容量要覆盖各行合计和目标值，超出容量的行会单独扩展。分段条只为正的有限值分配长度。`.min_length(...)` 默认是零，开启后尽量在原有填充范围内重新分配长度，空间不足时会增加填充范围，最多占满轨道。间隙优先缩小，点击间隙或未使用的轨道不会触发激活。柱图的最小长度同样适用于堆叠，正负方向分别处理。饼图可以用 `.min_angle(2.)` 给正值扇区至少两度的空间。默认不调整比例。设置下限后，点击范围跟随可见图形，提示中的数值和百分比仍根据原始数据计算。

用 `SegmentScale` 从一组行计算共同上限。已有各行总量时可调用 `from_totals`。有目标线时用 `.include(...)` 把目标也计入上限。数据不变时可以复用这份刻度。

```rust
use treen::{SegmentScale, SegmentedBar};

let rows = [[6.4, 0.0], [5000.0, 2000.0]];
let scale = SegmentScale::from_rows(&rows).include(5600.);
let bars = rows.into_iter().map(|row| {
    SegmentedBar::new_static(row).value(|v| *v).capacity(scale).target_tick(5600.)
});
```

#### 稳定标识和显隐

图表、行、系列各自有独立的标识。给可排序表格里的交互图传入稳定的图表 ID，用 `.row_id(|r| r.id)` 跟踪行，受控选择可用 `.selected_id(id)`。当前数据里找不到该行时不显示选中。用 `.selected(None)` 清空受控选择。位置和 ID 同时设置时最后一次生效。

动态系列用 `ChartSeries::new("显示名").id("稳定键")`，再传给 `.series_with_style(...)`、叠加线或图层。给同一张图中的不同系列使用不同的键。对应图例的显隐和键盘焦点会跟随这个键，更新过渡也按键匹配。重新排列仍在图中的系列时，自动配色保留该系列的主题色序号。移除后再次加入的系列可能获得新颜色，需要固定配色时显式设置 `.fill(...)` 或 `.stroke(...)`。

图例默认按唯一名称识别项目，重名按出现次序区分。饼图和分段条优先使用 `.row_id(...)`。可通过 `.hidden_series_ids(["pending"])` 控制显隐并通过 `.on_legend_toggle(|id, visible, window, cx| ...)` 接受切换请求。自定义图例从 `ChartLegendItem.id` 读取相同的键。原有的 `.hidden_series(...)` 和 `.on_legend_change(...)` 仍使用未过滤的图例序号。

#### 独立数据源和组合图层

一组对齐的行继续用 `BarChart`、`LineChart` 等构造器。不同采样频率、持续追加或需要自定绘制顺序时，给每个序列保留一份 `ChartData`，用 `LayerChart` 将它们放在同一组坐标轴上。完整示例见[联动图表](../examples/gallery/src/pages/chart/live.rs)，从仓库根目录运行 `cargo run -p treen-gallery --example chart_live`。

```rust
use treen::{ChartData, ChartLayer, ChartSeries, ChartViewport, LayerChart};

// Initialize these handles once in the host.
let visits = ChartData::bounded(100_000, [(0, 3), (1, 8), (2, 6)], cx);
let rates = ChartData::new([(0, Some(0.20)), (2, Some(0.35))], cx);
let view = ChartViewport::new(0., 4., cx);

// Reuse the same handles across renders and panels.
let chart = LayerChart::new("activity")
    .accessibility_label("访问量和转化率")
    .viewport(&view)
    .layer(ChartLayer::bars(ChartSeries::new("访问量").id("visits"), &visits))
    .layer(ChartLayer::line(ChartSeries::new("转化率").id("rate"), &rates).secondary())
    .secondary_domain(0, 1)
    .secondary_format(|v| format!("{:.1}%", v * 100.))
    .interactive_legend(true);

// Append in the incoming data handler.
visits.extend([(3, 7), (4, 12)], cx);
rates.push(4, 0.41, cx);
```

- `ChartLayer::bars`、`line`、`area`、`scatter`、`candles` 和 `custom` 共享布局。普通图层按添加顺序绘制，后添加的图层在上面。多组柱子默认并排。每层可以单独调用 `.secondary()`。主轴支持对数，次轴为线性。图层沿用已有的刻度、图例、路径缓存、悬停提示和无障碍描述。静态组合图用 `LayerChart::new_static().layer(...)`。
- 输入是数值对 `(x, y)`，按 x 稳定排序。非有限 x 被忽略。时间使用 Unix 毫秒，打开 `.time_axis(true)` 后默认显示 UTC。日期类型可以先用 `ChartTime::unix_millis` 转换。取值器和数据源都接受 `Option<V>`。`None` 或非有限值在折线、面积中留下断点，零保留为有效值。某层在另一层的时间点没有采样时保持本层连线，提示中仅出现该位置有值的层。
- 交互按可见层的横坐标并集导航，相同 x 的重复点按出现次序配对。`.on_activate(...)` 的 `index` 和 `.selected(...)` 对应当前展示的并集位置，过滤、缩放和抽样都可能改变它。业务联动优先用 `.on_point_activate(...)` 的 `ChartPoint.x`、`occurrence` 和 `series_id`。点击具体图形时返回层标识，按键激活整个横坐标时 `series_id` 为空。
- `ChartData::new` 保留所有点。`bounded` 只保留横坐标最新的一定数量，容量零不保留点。`push` 和 `extend` 按时间追加的均摊开销为每点常数，迟到样本会触发稳定排序和索引重建。定长数据源分批处理乱序数据，限制排序时的暂存量。整体换源可调用 `replace`。`point(i, cx)` 按当前有序缓冲区下标查询，`nearest(x, cx)` 查最近的原始点。缺失值的 y 为 `f64::NAN`。复制句柄共享历史。带标识的图会订阅数据源，在不同的 `ChartView` 内只让相关面板失效。静态图由宿主刷新。
- 二分截取可见范围后，组合图按分类轴每两个物理像素分一组，向上取整到 32 的倍数，范围在 64 到 16,384 之间。读屏时下限为 1,024 组。首帧用显式尺寸、面板或窗口估计，挂载的图下一次构建时使用上一次布局的绘图区长度。用 `.sample_buckets(n)` 固定组数，`.sample_buckets(0)` 逐点展示。
- 普通信号在可见记录不超过组数两倍时逐点展示，超过后按顺序保留首尾、极值和真实断点。完整分组复用索引，顺序追加不会让历史分组全部失效。相同时间轴直接共用行号，稀疏时间轴按序合并。散点按屏幕位置查找附近标记。提示、键盘和框选读数对应展示点，聚合与导出应使用原始数据。
- 连续线和面积保留视口外相邻点，平滑曲线额外保留切线所需的邻点。线段跨过整个视口时仍会裁剪绘制。外部点不进入导航、提示和标记，缺失值仍会断开路径。

#### 组合、标识和自定义图形

- `ChartData::keyed([(id, x, y)], cx)` 和 `bounded_keyed` 让键随记录一起排序、淘汰。用 `push_keyed`、`extend_keyed`、`replace_keyed` 更新，用 `point_id` 查询。未配置键的数据源不分配逐点键列。每个数据源的键应唯一。不同图层共享的键应代表同一行。
- `ChartPoint.occurrence` 取保留历史内同一 x 的原始序号，抽样跳过的点也计入。滚动淘汰可能改变序号，长期跟踪用 `point_id`。选择键通过 `selected_id` 指定，抽样时会为选中点保留位置。多个源在同一横坐标有不同键时，键盘按行导航，默认使用首个带键的可见层。点击标记时按命中图层返回键。图层的 `ChartSeries::id` 同时用于图例、颜色、过渡、激活和提示。
- 折线与面积图层支持 `.step()`、`.linear()`、`.smooth()` 和 `.dots()`。同一线性轴上的堆叠柱按正负分开累加，面积图单独成组。抽样同时保留累计边界的极值。堆叠和 `.tooltip_total(...)` 会按横坐标及重复序号回查该行的原始观测，真实缺项留空。合计适用于单位相同的系列。
- 组合图支持 `.horizontal()`、`.target("目标", &goals)` 和 `.moving_average("均线", &data, 7)`。需要单独指定次轴、线型或抽样方式时，用 `ChartLayer::target` 和 `ChartLayer::moving_average`。均线先按保留历史计算，再裁剪和抽样，窗口内有缺失或不足完整周期就留空。每个源缓存最近使用的一种周期，按序追加时复用重叠部分。目标与均线不加入合计。
- `ChartLayer::validate` 和 `LayerChart::validate` 返回 `Result<(), ChartLayerError>`。折线堆叠、主对数轴堆叠、柱图曲线、零周期均线、横置或反向 K 线等配置会返回具体错误。直接挂载无效配置时显示带有本地化说明的警报。
- `ChartLayer::candles(style, &open, &high, &low, &close)` 以收盘序列为准，按横坐标和重复序号顺序匹配四列。任一字段缺失就跳过该周期。分组时取首根开盘、最高、最低和末根收盘，使用末根完整周期的坐标与标识。精确模式、按键选中数据或启用提示合计时保留每个完整周期。合计只计入收盘值。
- 自定义图层实现 `Shape::paint`，通过 `ChartLayer::custom` 加入组合图。`Plot` 提供可见样本、原始下标、点键、系列标识、动画进度和光标。`plot.point(i)` 返回窗口坐标，`plot.x`、`plot.y` 可正向或反向映射。用 `plot.hit`、`hit_rect`、`hit_polygon`、`hit_test` 注册点、矩形、多边形或自定义区域。`Shape::prepaint` 可用 `plot.child_at` 测量和定位 GPUI 子元素，`Shape::hover` 在图形和子元素上方绘制选中态。参见[峰值标记](../examples/gallery/src/pages/chart/live.rs)。
- 独立图形实现 `PlotRenderer`，用 `PlotView::new(id, len, plot)` 挂载，或用 `PlotView::new_static(plot)` 绘制无状态图形。`update` 接收光标和入场进度，`describe` 描述当前项，`prepaint` 准备布局和提示，`paint` 返回命中函数。`cursor_marks` 可返回细分到系列的命中结果。`row_ids`、`selected_id`、`on_selection_change` 和 `on_activate` 沿用图表的行级交互。用 `ChartTooltip::place` 放置提示，`PathScope::with` 和 `PathCache::paint` 按几何与数据键复用路径。
- `ChartScale<T>` 的 `project` 可以返回像素、颜色或其他输出。内置 `LinearScale`、`PointScale`、`BandScale`、`OrdinalScale` 和 `Scale::logarithmic`。`ChartAxis` 使用任意像素比例尺绘制网格与刻度，`ChartPath` 可独立构建路径。自定义图形可以用 `LinearScale::normalize` 或 `project` 在原始类型中求差。启用 `decimal` 特性可使用 `Decimal`。
- 连续横轴、普通柱图、折线、面积、散点和 K 线支持在原始数值中扣除坐标原点。大整数和 `Decimal` 的线性纵轴用同类型的 `y_domain`、`secondary_domain` 或一组明确的主轴刻度指定狭窄范围。先设置系列或先给范围都可以。连续横轴和自动适配价格的 K 线也能自行选择原点。相近的大整数和小数位数相同的定点数共用一个原点。差值过大或小数位数混合时会暂存原值。行式图表在构建完毕后释放临时列。
- 例如 `let p = u128::MAX;` 后使用 `BarChart::new("counter", [p - 2, p - 1, p]).series("读数", |v| *v).y_domain(p - 3, p)` 能画出高度比 1、2、3。`number_format` 接收还原后的 `ChartNumber`，可直接用 `format!("{v}")` 格式化。整数原点下的非整数读数可用 `Float` 无损表达时直接返回浮点值，大整数旁的小数部分由 `Fractional { negative, whole, fraction }` 单独保存，符号作用于整个值。已有穷举匹配需要覆盖该变体。数值提示的 `formatted` 保留格式化文本，原有的 `value_format` 和 `ChartTooltipRow::value` 仍然通过 `f64` 表达原始单位，超出精度时会舍入。已有的自动零基线、堆叠和对数计算仍用 `f64`。
- 连续追加很大的坐标时，先用 `ChartData::relative((起始横坐标, 起始纵坐标), Some(容量), cx)` 创建空数据源。无限历史用 `None`，无需平移的轴传 0。随后直接追加原值。原点仅用于存储。柱图和面积图仍从原始单位的零开始，零在可见纵轴外时取最近的轴端。历史保留两个 `f64` 差值，`point`、`nearest`、视口、`ChartPoint::x` 和自定义绘制使用相对坐标。`point_value`、默认刻度和提示会还原原始单位。`LayerChart` 的轴范围和参考线接收原值。同轴数据源应共享原点，堆叠和对数轴要求纵轴原点为零，`validate` 可检查冲突。请让原点靠近工作区间，差值本身超出 `f64` 精度时仍会舍入。

#### 共享视口和框选

行式图表的视口、框选和联动光标使用传给 `x_value` 的原始单位。纵轴启用联动时同理。显式选择 `ChartData::relative` 的图层仍使用差值视口。共享同一视口的图表应保持相同的坐标约定。`ChartViewport` 的边界类型为 `f64`，超出可分辨范围的相邻大整数建议使用共同的固定原点和差值视口。

柱、线、面积、散点、K 线和组合图都能使用 `.viewport(&view)`。视口控制横轴数据范围，横向柱图沿竖直的分类轴操作。数值图共用同一数值单位，时间图共用 Unix 毫秒，类目图用从零开始的原始行号。视口优先于 `.x_domain(...)`。将同一视口传给多张图，可以同步范围、光标和框选区间，图表宽度或采样频率可以不同。当前操作的图负责提示和读屏，其他图按数据坐标画联动线。放大到两次采样之间的空白区间时，视口仍响应缩放、平移和重置。

| 操作 | 效果 |
| --- | --- |
| Ctrl 或 ⌘ 加滚轮、触控板捏合 | 围绕指针缩放，普通滚轮继续滚动页面 |
| 拖动绘图区 | 平移当前范围，不能移出完整范围 |
| Shift 加拖动 | 框选横轴区间，向反方向拖动也可以。拖动结束不激活图形 |
| 聚焦后按加号、减号 | 围绕中心缩放 |
| Page Up、Page Down | 向前或向后移动半个窗口 |
| `[`、`]` | 在光标位置设置选区起点、终点 |
| 数字 0 | 恢复完整范围并清除框选 |

宿主用 `range(cx)`、`selection(cx)`、`cursor(cx)` 读取数据坐标，在 GPUI 中用 `cx.observe(view.entity(), ...)` 观察变化。可通过 `set_range`、`set_selection`、`zoom`、`pan` 和 `reset` 控制视口。框选是一个横轴区间，宿主可以将它用于筛选或调用 `set_range` 放大选区。实时窗口使用 `set_domain` 推进完整范围。当前视口停在最右端时跟随新增数据，查看历史时尽量保留原范围。首次构造传入无效范围时回退到 0 至 1，后续无效范围更新忽略。

默认只操作分类轴。`set_min_span(6., cx)` 限制最小显示跨度。已知主数值轴单位一致时，可用 `set_value_domain(Some((0., 100.)), cx)` 开启双轴平移和缩放，传入 `None` 恢复独立数值轴。对数轴要求正下界。`ranges` 读取两个范围，`set_value_range`、`set_min_value_span`、`pan_values`、`zoom_values` 单独操作数值轴。按住 Alt 再用 Ctrl 或 ⌘ 加滚轮可以只缩放数值轴。

宿主可在 `TreenChartViewport` 上下文中绑定 `ChartAction`。例如在初始化时调用 `cx.bind_keys([gpui::KeyBinding::new("ctrl-u", ChartAction::ZoomValuesIn, Some("TreenChartViewport"))])`。动作还包括重置、翻页、设置框选边界、清空框选和缩放到选区。方向键和首尾导航分别绑定 `PreviousPoint`、`NextPoint`、`FirstPoint`、`LastPoint`。`TreenChartHorizontal` 使用左右键，`TreenChartVertical` 使用上下键。GPUI 的 JSON 键位配置可用 `["treen::ChartAction", "NextPoint"]` 构造动作。

#### 仪表盘局部重绘

单图可以直接使用构造器。同一页面有多张数据量较大的图时，可以为每个面板保存一个 [`ChartView<T>`](../crates/ui/src/chart/view.rs)。宿主初始化时创建一次，渲染时复制句柄。把标签、系列和样式的构造放进闭包，GPUI 复用其他面板时便能跳过它们的数据读取。

```rust
use treen::{ChartView, LineChart, prelude::*};

let visits = ChartView::new(vec![("一月", 186), ("二月", 305)], |rows, _| {
    LineChart::new("visits", rows)
        .label(|row| row.0)
        .series("访问量", |row| row.1)
        .size_full()
        .into_any_element()
}, cx);

let page = div().child(visits.clone().h(px(180.)));
visits.set_data(vec![("一月", 186), ("二月", 318)], cx);
```

`set_data` 在新数据到达时调用，只通知对应面板。将会变化的输入一起放进 `T`，包括会影响取值的筛选条件。主题颜色和翻译应在闭包内读取，Treen 切换主题或语言时会刷新窗口。需要在更新后跟踪同一行时可继续使用 `.row_id(...)`。

`ChartView` 中的内置组合图可将光标、框选色带和标准提示绘制在面板缓存外。移动指针只需更新读数与标记，数据、布局和视口范围变化时重建相关面板。自定义图形或提示、受控选择、选择监听、附加参考线和动画等需要读取当前状态的配置继续走完整绘制流程。浮层遮挡或移开时，即使鼠标没动也会重新判断悬停。可穿透的浮层不会打断悬停。

面板的默认尺寸为全宽、高 240 px。GPUI 直接按面板的布局尺寸分配空间。改变高度时给内部图表加上 `.size_full()`，颜色等视觉样式仍设置在图表上。尺寸、裁剪或文本样式变化时 GPUI 会重新绘制。GPUI 0.3.0 的缓存回放不会重新生成无障碍节点。窗口正在构建无障碍树或使用检查器拾取元素时，面板保留原来的实体并逐帧渲染。参见[双图示例](../examples/gallery/src/pages/chart/example.rs)，可用 `cargo run -p treen-gallery --example chart` 独立运行。

#### 图表构造与样式

- 坐标轴可用 `.grid_columns(n)` 增加等宽网格列，`.grid_dashed(true)` 显示虚线，`.y_axis_inside(true)` 把数值刻度移到绘图区内，`.y_padding(high, low)` 在两端额外留白。柱组的占宽比例用 `.bar_ratio(...)`，组内像素间距用 `.bar_gap(...)`，类目轴两端额外留白用 `.bar_outer_padding(...)`。用 `.bar_corners(...)` 分别设置四角，堆叠内部交界保持直角。普通柱图和组合图可用 `.direction(BarDirection::Up)` 选择正值方向，另有 `Down`、`Right`、`Left`。`.horizontal()` 等同于 `Right`。`.bar_fill(|mark| ...)` 可读取 `BarGeometry` 的实际边界、绘图区边界、系列、行号、正负、方向和原填充。普通柱图的 `.label_color(|row| ...)` 可以逐行指定数值标签颜色。K 线实体宽度用 `.body_width_ratio(...)` 和 `.max_candle_width(...)`。
- `.bar_fill_by_row(|r| r.rate, |rate, mark| ...)` 在构建时提取每行需要的字段，绘制时按原始行号取回，排序和筛选都不会改变对应关系。传入自有行时可用 `Clone::clone` 提取整行。两种填充回调由最后一次设置生效。普通离散柱图的类目或分组小于一个物理像素时，相邻柱默认按像素合并，保留基线两侧的极值。自定义填充接收实际画出的代表行和几何，点击命中对应行，键盘和数值提示仍可访问原始样本。堆叠或依赖逐柱描边时保留单柱几何。回调需要逐根柱执行时使用 `.aggregate_bars(false)`。
- `.category_count(n)` 为离散轴保留至少 n 个位置，空位在末尾，不加入键盘或指针导航。柱图和 K 线按槽居中，折线、面积和散点按等距点放置。显式连续坐标和联动视口优先使用自身范围。控制刻度数量仍用 `.x_tick_count(n)`。
- `.bar_label(|row, series, value| ...)` 自定义柱端文字，参数依次为行号、未隐藏前的系列序号和原始单位的 `ChartNumber`。堆叠柱的两端各传入对应累计值。使用 `.bar_label_by_row(read, label)` 时第一个参数改为提取出的行上下文。空字符串隐藏该标注。两个接口会打开数值标签，后续可用 `.value_labels(false)` 关闭。提示、坐标轴与无障碍读数保持原格式。
- `series_with_fill`、`ChartSeries::fill` 和填充回调直接接收 GPUI `Background`。非纯色背景会保留原始渐变色域、角度、色标或纹理。面积图的轮廓等需要单一颜色时可用 `ChartFill::native(background, ink)` 指定代表色，或单独设置 `stroke`。
- `mark.gradient(base, tip)` 从柱底向柱顶渐变，自动跟随横竖、反向与正负。`mark.gradient_between((0., pale), (mark.data_range.1, ink))` 按整张图的数值范围共用色带。`domain` 含刻度取整或指定的上下限，`span` 为本段起止值，堆叠时为累计位置。`gradient_position(v)` 返回从柱底到柱顶的位置，允许超出 0 到 1。使用高精度原点时，`mark.coordinate(value)` 将原始阈值转换到上述坐标系。
- 密集柱图中，`gradient_between` 的两个色标都在可见轴域内且未设置最小柱长时，组件按柱边缘对齐后的物理像素位置从共用色带取色。相邻柱只有在像素边缘一致、颜色与色标一致、合并方向不改变渐变时才能共用矩形。斜向渐变、纹理和原生非纯色背景保留各自的绘制边界。合并只影响绘制，回调中的 `span`、点击命中、键盘导航和提示仍使用原始数据。
- 饼图的 `.pad_angle(degrees)` 设置扇区间隙，`.slice_radii(|row| (inner, outer))` 逐行读取半径比例，点击时排除间隙和内孔。`.slice_label(|row| ...)` 用外侧引线文字替代自动数值标签，不改变图例或提示，空间不足时省略。`.label_line_color(...)` 按行设置引导线颜色。饼图和雷达图都支持 `.outer_radius(...)`、`.label_gap(...)`、`.label_color(...)`。雷达图用 `.label_element(|row| ...)` 返回 GPUI 元素，`.label(...)` 保留提示和读屏所需的文本。
- 桑基图使用 `.node_align(SankeyAlign::Justify)`、`.iterations(6)` 和 `.value_scale(SankeyValueScale::Linear)` 作为默认布局。节点还可左对齐、右对齐或居中。平方根映射只改变几何权重，提示保留原值。可用 `.node_color(...)`、`.node_corner_radius(...)`、`.link_opacity(...)`、`.min_link_width(...)` 和 `.label_gap(...)` 控制样式。`.node_labels(|id, value| ...)` 返回多行 `SankeyLabel`，可以分别设置颜色和字号。传入的是原始流量，提示和读屏仍使用 `.node_label(...)` 指定的名称。

十种图表都可用 `.appear(true)` 开启入场动画，默认关闭。柱图从基线展开，折线、面积、组合图和 K 线从左向右显示，饼图和环图按角度展开，分段条沿轨道填充，雷达图从中心展开，桑基图的节点与连线淡入。动画使用主题的 `duration_enter` 和 `easing_out`。同一图表更新数据时默认不会重新播放。设置 `.appear_key(key)` 可在键改变时重新播放，同时保留图例和键盘位置。开启减少动态效果，或用鼠标、键盘选中数据时，会立即显示完整图表。

`.animate_changes(true)` 让后续更新按主题时长插值。带 `.row_id(...)` 的行按标识匹配，其他行按显示位置匹配。新行直接显示，过渡中再次更新会从当前进度继续。桑基图按连线两端匹配。开启减少动态效果或查看数据时直接使用最新值。默认关闭，静态图不保留动画状态。

`.status(ChartStatus::Auto)` 在没有有效数据时显示本地化空态。`Loading` 显示骨架和提示，`Error(message)` 显示宿主提供的错误，空字符串使用组件译文。`Empty` 可以主动隐藏旧数据。省略 `.status(...)` 时沿用原来的空绘图区。

默认提示框按窗口大小排版，空间不足时优先保留数值，缩略标题和系列名。读屏描述保留完整文本。自定义提示框内容只构建一次，超出窗口的部分会被裁剪。

`BarChart`、`LineChart`、`AreaChart` 和 `ScatterChart` 共用一套取值方式。用 `.label(...)` 读取分类标签，每调用一次 `.series(...)` 增加一个序列。

```rust
use treen::{BarChart, gpui::IntoElement};

struct Month {
    number: usize,
    name: &'static str,
    desktop: usize,
    mobile: u64,
}

fn visits(months: &[Month]) -> impl IntoElement {
    BarChart::new("visits", months)
        .accessibility_label("访问量")
        .row_id(|month| month.number)
        .label(|month| month.name)
        .series("桌面端", |month| month.desktop)
        .series("移动端", |month| month.mobile)
}
```

序列依次使用主题的 `chart-1` 到 `chart-5`，超过五个时循环使用。浅色和深色预设都采用 [shadcn/ui 的 Blue 色阶](https://github.com/shadcn-ui/ui/blob/7d685c2bd1f478c9227ccf762c5724d98d15bbcd/apps/v4/app/legacy-themes.css#L1-L8)，依次为 300、500、600、700、800。

可以在[主题 JSON](#主题颜色) 的 `colors` 中单独覆盖任意一项。例如，`{"colors":{"chart-2":"#0a9384"}}` 将第二个序列改为青绿，其余四种颜色沿用预设。省略 `mode` 时使用浅色预设，深色主题在顶层设置 `"mode": "dark"`。只想改变某张图中的一个序列时，使用 `.series_with_color(...)`。

默认有两个及以上图例项时，图表下方自动显示图例，可用 `.legend(...)` 强制显示或隐藏。`.legend_position(ChartLegendPosition::Top)` 把图例移到上方，`Bottom` 放在下方，`Right` 放在右侧。`.legend_align(gpui::JustifyContent::Start)` 控制沿行或列的对齐。这两个设置都会显式显示图例，后续仍可用 `.legend(false)` 隐藏。并排报表可隐藏内置图例，在标题栏用 `fill.legend_item("已通过", cx)` 组合共享图例，也可以用 `fill.swatch(px(8.))` 单独取出色块。非有限数值视为缺失，折线和面积在该处断开，柱状图不绘制该柱。

用 `.legend_height(px(44.))` 为并排图的上、下图例预留相同高度，多出的内容会裁剪。`.legend_content(|item, window, cx| ...)` 可以为每个图例项返回自定义元素。`.interactive_legend(true)` 为带标识的图添加可点击、可聚焦的图例，按 Enter 或空格切换显示。点击图例不会激活数据。隐藏的序列不参与堆叠、定轴或自动合计，原来的配色和系列编号保留。全部隐藏后仍可用图例恢复。

宿主需要保存显隐时，用 `.hidden_series(indices)` 传入隐藏项，用 `.on_legend_change(...)` 接收 `ChartLegendChange { index, visible }`。索引对应未隐藏时的图例顺序，包含有名字的目标、叠加线和参考项。仅使用回调时组件仍会自行切换显示。

`.horizontal()` 把柱状图的分类从上到下排列，正值从基线向右延伸，负值向左。`.x_axis(...)` 仍控制分类标签，`.y_axis(...)` 仍控制数值标签。`.y_domain(...)` 和 `.y_ticks(...)` 始终作用于数值轴。分组、堆叠和每行目标可照常使用。

柱状图、折线图、面积图、散点图和 K 线图都支持 `.reference_line(225)`。每次调用添加一条贯穿绘图区的虚线，横向柱状图中显示为竖线。参考线独立于网格，不改变数值范围。超出范围或非有限的值会被忽略。

并排柱状图过密时，先去掉组间空隙。如果每根柱子仍分不到一个物理像素，绘制时会合并相邻分类，按序列分别保留基线上下的极值和对应填充。鼠标提示和方向键仍按原始数据逐行取值。

| 组件 | 专有选项 |
| --- | --- |
| `BarChart` | 默认各序列并排，`.horizontal()` 改为横向，`.stacked()` 改为堆叠，`.target(...)` 标出每个分类的目标 |
| `ScatterChart` | 独立绘制各点，指针根据横纵距离选择最近的点，同一横坐标可以有多个值 |
| `LineChart` | 默认平滑曲线，`.linear()` 改为直线，`.step()` 改为阶梯线，`.dots()` 标出每个数据点 |
| `AreaChart` | 默认各序列互相重叠，`.stacked()` 改为堆叠，同样支持 `.linear()` 和 `.step()` |

只画趋势时，`LineChart::new("trend", data).series("访问量", |v| *v).sparkline().h(px(48.))` 会隐藏两条轴、网格和图例，同时关闭交互。高度仍由 `.h(...)` 决定。需要提示框时可在 `.sparkline()` 后调用 `.interactive(true)`。

图表默认使用纯色。需要为某个序列添加斜纹时，单独调用 `.series_with_fill(...)` 并传入 `ChartFill::striped(background, stripe)`。图例和提示框沿用该序列的填充。

`ChartFill::stripes(base, ink, width, interval)` 可以设置斜纹的粗细和间距，`checkerboard(base, ink, size)` 绘制方格，`gradient(from, to, degrees)` 绘制双色线性渐变。柱、线、面积、散点和雷达图共用 `.series_with_fill(...)` 和 `.series_with_style(ChartSeries::new(name).fill(fill).stroke(stroke), read)`。折线和雷达轮廓的 `ChartStroke` 可用 `.dashed(on, off)` 指定虚线段长和间隔，柱子边框使用 GPUI 的实线或虚线。饼图和分段条也能通过 `.series_by_row(...)` 一次读取名称、数值和填充。

Gallery 的「可选斜纹填充」示例在[浅色主题](../examples/gallery/themes/light.json)和[深色主题](../examples/gallery/themes/dark.json)里自定义了 `chart-stripe`，只给第六个序列使用，前五个序列保留默认色。

```rust
use treen::{BarChart, ChartFill, theme::ActiveTheme as _};

let theme = cx.theme();
let ink = theme.color("chart-stripe").unwrap_or(theme.warning);
let stripe = ChartFill::striped(theme.background, ink);
let months = [("一月", 36, 52, 65, 44, 31, 24), ("二月", 58, 80, 68, 36, 46, 34)];
BarChart::new("region-orders", months)
    .label(|r| r.0)
    .series("华北", |r| r.1)
    .series("华东", |r| r.2)
    .series("华南", |r| r.3)
    .series("华中", |r| r.4)
    .series("西南", |r| r.5)
    .series_with_fill("待分配", stripe, |r| r.6)
```

若同一序列内每根柱子的状态不同，用 `.series_by_row(|row| (row.status, row.amount, row.fill))` 逐行返回名称、数值和填充。纯色可以直接传入颜色。该序列的图例只收录有效数值，按首次出现的顺序列出不同的名称和填充组合。

柱状图有两项及以上图例时默认显示图例。图例和间距合计超过图表高度的一半时，自动隐藏整组图例，提示框和键盘导航仍保留每根柱子的信息。用 `.legend(true)` 强制显示完整图例时，请为换行预留高度。只想用不同深浅的颜色突出最近几天时，可以用 `.legend(false)` 始终隐藏图例。

`.target(name, read)` 给每个分类画一条短线，横跨该组柱子或整根堆叠柱。目标参与自动定轴，堆叠时只累加各序列的数值。非有限目标会被跳过。固定坐标范围时，越界目标只保留在提示框和读屏文本中。目标线默认使用主题前景色，可用 `.target_color(...)` 更改。柱图的 `.target_tick(read)` 和分段条的 `.target_tick(amount)` 只画目标线，省去图例和提示中的目标项。

平滑曲线使用单调三次插值，相邻两点之间不会高过较大值或低过较小值，全为正数的序列不会画到零线以下。堆叠时正值从零向上累加，负值从零向下累加。缺失值不参与累加，所属面积在这里断开。数值为零时保留数据点。

平滑折线的某一连续段如果拐点多于该段覆盖的物理像素列，绘制时会按横坐标分组。每组宽度取一个物理像素和线宽一半中的较大值，保留组内最高点和最低点的原坐标及先后顺序，并保留整段首尾。极密集的相邻转折可能合并，缺失值两侧仍分开绘制。面积图不做这种合并。鼠标、键盘和读屏仍按原始数据定位。

柱状图、饼图、环图和分段条用 `.value_labels(true)` 直接显示数值。竖向柱图按当前柱端位置居中绘制每个可见柱子的数值，首尾标签靠近绘图区边缘时向内移动。相邻标签可以重叠，组件不会因为类目窄或标签相交而省略数值。堆叠柱分别标注正向和负向的合计。较小的扇区会尝试在两侧空白处用引线标出数值。扇区和条内标签放不下时会省略，原始数值仍可从交互图的提示中读取。环图可以用 `.center_label("950")` 显示宿主计算的合计。分段条默认高度为 12 px，显示段内文字时需给文字和图例预留高度。

主题 `tokens.metrics` 中的 `chart_height`、`chart_bar_max_width`、`chart_bar_radius`、`chart_bar_ratio`、`chart_line_width`、`chart_area_opacity`、`chart_legend_swatch` 控制默认高度、最大柱宽、圆角、组宽比例、线宽、面积透明度和图例标记尺寸。单张柱图可以用 `.max_bar_width(px(30.)).bar_radius(px(3.))` 覆盖主题。

刻度、数值、图例和提示框以 `tokens.typography.small` 的字号、字重和行高为基础，提示框标题和数值另用中等字重。提示框的最小宽度为 8 rem，受窗口宽度限制。柱端数值默认用 `foreground`，刻度用 `muted-foreground`。`.text_color(...)` 同时设置这两处颜色，`.label_color(...)` 可以按行单独指定数值颜色。横向柱的数值移到柱内时，默认按背景色选择对比色。

分组柱默认使用 `tokens.spacing.s2` 作为组内间距，间距达到每根柱子可用宽度的三分之一时取消默认间距。桑基图的同列节点间距默认使用 `tokens.spacing.s12`。单图设置 `.bar_gap(...)` 或 `.node_gap(...)` 时优先采用指定值，包括零。键盘焦点框的宽度使用 `tokens.metrics.focus_ring_width`，与图表的距离使用 `tokens.spacing.s2`。

图表的外观参照 [shadcn/ui Base Nova 的图表](https://ui.shadcn.com/r/styles/base-nova/chart.json)：文字为 12 px，刻度用 `muted-foreground`，网格线用半透明的 `border`，光标线用 `border`，柱状图的光标带用 `muted`。提示框用 `background` 底色和半透明边框，标题和数值沿用正文字体并使用中等字重。每行依次是 10 px 色块、弱化的名称和数值。图例的色块为 8 px，条目间隔 16 px。并排的柱子四角都是 4 px 圆角，堆叠时只有整根柱子的两端有圆角。面积的填充不透明度为 0.4，雷达图为 0.6。数值默认按千位分组，例如 `1,234.5`。绝对值小于 `1e-6` 的非零数用科学计数法显示，以免与零混淆。

图表默认占满父容器宽度。除横向分段条外，高度默认为 240 px，图例计入这个高度。用 `.w(...)` 和 `.h(...)` 调整。数值轴默认包含零和全部数据，两端落在取整的刻度上，约分为四段，可用 `.y_ticks(...)` 调整段数，上限为 1,000 段。`.y_domain(min, max)` 固定两端，超出范围的部分被裁掉。落在边界上的数据点显示完整圆点，越界的点只在提示框和读屏文本中保留原值。`.value_format(...)` 默认作用于数值标签、刻度、提示框和读屏文本，`.y_tick_format(...)` 仅覆盖数值轴。竖向柱图、折线图、面积图和 K 线图的数值轴宽度按最长的刻度文字确定。横向柱图根据可用高度挑选分类标签，左侧最多占一半宽度，过长的名称用省略号截断，提示框和读屏保留完整名称。其他图表的水平分类轴根据首尾和较长标签的实测宽度选择候选刻度，容器变宽或变窄时重新计算间隔。绘制时再检查每个候选标签的实际宽度，省略放不下或与上一项过近的标签。省略标签不影响鼠标或键盘选中该分类。`.grid(false)`、`.x_axis(false)` 和 `.y_axis(false)` 分别隐藏网格线和两条轴的标签。

#### 连续横轴、混合图和次轴

`.x_value(...)` 按数值间隔定位。`.x_time(...)` 接受 `chrono` 的日期、日期时间和 `i64` Unix 毫秒，按实际经过的时间留出缺口。默认标签用 UTC。可以用 `.x_tick_format(...)` 格式化坐标，或用 `.label(...)` 提供每行标签。数据按横坐标稳定排序，跳过无效坐标和 `.x_domain(min, max)` 以外的行。事件和自定义提示仍返回输入行号。相同横坐标的点最好用稳定的 `.row_id(...)` 区分。

`.y_log(true)` 使用以 10 为底的对数轴，只绘制正值，非正数形成断点。自动刻度优先用 10 的整数次幂。需要固定范围时给出两个正数。`.x_axis_title(...)`、`.y_axis_title(...)` 和 `.y_unit(...)` 分别设置轴标题和数值单位。

```rust
use treen::{BarChart, ChartSeries, ChartStroke, gpui::px, theme::ActiveTheme as _};

let t = cx.theme();
let daily = [(1, 180, 0.38), (2, 200, 0.41), (4, 240, 0.47)];
let mean = ChartSeries::new("三次均值")
    .stroke(ChartStroke::new(t.chart_4, px(2.)).dashed(px(5.), px(3.)));
BarChart::new("mixed", daily)
    .x_value(|row| row.0)
    .series("用时", |row| row.1)
    .y_unit("h")
    .moving_average(mean, 3, |row| row.1)
    .secondary_series("转化率", |row| row.2)
    .secondary_domain(0, 1)
    .secondary_format(|v| format!("{:.0}%", v * 100.))
    .reference_band("达标区间", 180, 220, t.chart_2.opacity(0.12))
    .named_reference_line("目标", 200, t.chart_3)
    .interactive_legend(true)
```

`.line_series(...)` 叠加主轴折线。`.moving_average(..., 7, ...)` 取显示顺序中最近七条有效且连续的记录，不足七条或窗口内有缺失值时断开。计算七个自然日的均值时应先按日补齐输入。`.secondary_series(...)` 使用独立刻度，`.secondary_title(...)` 设置该轴标题。叠加线、区间和命名参考线进入图例与提示，不参与堆叠或合计。参考项不改变数据范围。

#### 报表刻度和提示

```rust
use treen::{BarChart, ChartTooltipPosition};

let daily = BarChart::new("daily", [("12/1", "12月1日 周二", 620.), ("12/4", "12月4日 周五", 1039.)])
    .label(|row| row.0)
    .tooltip_title(|row| row.1)
    .series("工时", |row| row.2)
    .y_tick_values([0, 1200, 2400])
    .y_tick_format(|v| format!("{v:.0}"))
    .value_format(|v| format!("{v:.1} h"))
    .value_labels(true)
    .x_tick_count(2)
    .tooltip_position(ChartTooltipPosition::Above);
```

柱、线、面积、散点和 K 线共用以下设置。

- `.y_tick_step(1200)` 让自动范围向两端扩展到步长的整数倍。已有 `.y_domain(min, max)` 时从下界开始，最后不足一个步长的位置不补刻度。步长无效或超过 1,000 个区间时沿用自动分段。
- `.y_tick_values([0, 1200, 2400])` 同时指定刻度与网格线。未指定范围时，至少两个不同刻度的首尾决定上下界。显式范围会过滤越界刻度。与 `.y_ticks(...)`、`.y_tick_step(...)` 连用时，最后一次设置生效。
- `.x_tick_count(2)` 只请求首尾，`.x_tick_indices([0, 6, 13])` 按从零开始的原始行号指定位置，`.x_keep_last(true)` 让自动抽稀优先保留末项。仍会省略放不下的标签。
- `.tooltip_title(...)` 单独设置提示和读屏使用的分类名。`.tooltip_position(ChartTooltipPosition::Above)` 优先放在图外上方，空间不足时移到下方。`Beside` 放到侧面，还可指定 `Left`、`Right` 或 `Below`。`Auto` 沿用默认位置。

饼图和分段条的 `.tooltip_total("合计")` 汇总可见部分，忽略未用容量和目标。柱、线、面积和散点图的 `.tooltip_total("合计")` 对当前分类的有效序列求和，跳过缺失值和目标。序列之间有重叠时，可以用 `.tooltip_total_by("合计", |row| row.total)` 读取业务合计。合计也会进入自定义提示和读屏文本。

指针和键盘共用一个光标。指针移到图上时，光标落在最近的分类，柱状图高亮整条分类带，折线和面积图显示一条竖线和各序列的圆点，旁边的提示框列出该分类的全部数值。横向柱状图的提示框优先显示在当前行上方，其他直角坐标图优先显示在光标右侧，空间不足时改到另一侧。

`.tooltip_value(|index, row| ...)` 可按原始下标、`row.series_id` 或 `row.point_id` 修改 `row.formatted` 和 `row.value_color`，读屏沿用格式化后的值。按行构造的图表还可用 `.tooltip_value_by_row(|r| r.unit.clone(), |unit, row| ...)` 提前提取所需上下文。排序、裁剪和过滤后仍取原始行，原始行可以是借用数据。桑基图按节点索引和端点标识处理，组合图使用展示时间轴的并集索引。

十种图表均可用 `.tooltip_content(...)` 自定义提示框内容。闭包只在选中项有可显示的值时执行，返回任意 GPUI 元素。图表继续提供外框、定位和读屏描述。

```rust
use treen::{BarChart, gpui::{ParentElement, div}};

BarChart::new("visits", [("一月", 186), ("二月", 305)])
    .label(|row| row.0)
    .series("桌面端", |row| row.1)
    .tooltip_content(|tip, _, _| {
        let row = &tip.rows[0];
        div().child(format!("{} · {} {}", tip.label, row.name, row.formatted))
    })
```

`ChartTooltip` 中的 `index` 是原始行号，跳过无效扇区或分段时仍可索引原数据。桑基图使用节点在有效连线中首次出现的序号。`label` 是当前显示名，`rows` 按展示顺序提供非空的 `ChartTooltipRow` 切片，包括可用的目标值。每项包含名称 `name`、原始数值 `value` 和格式化文本 `formatted`。这些数据只在闭包内借用。

插入数据或重新排序后，键盘光标默认跟随非空的分类标签，标签为空时按原位置定位。标签重复、会改名或需要切换语言时，使用 `.row_id(|row| row.id)` 提供唯一且稳定的标识。柱状图、折线图、面积图、散点图、K 线图、饼图、横向分段条和雷达图都支持这个选项。桑基图按节点 ID 定位。当前项被删除或图表关闭交互时清除光标，之后追加数据不会恢复旧选择。指针仍按当前位置命中图形。

页面滚动使图表移到静止的指针下方或从它下方移开时，光标也随之更新，不需要等指针移动。指针停在图表上不会把光标从键盘手里抢回来，移到另一个分类时才会。

十种图表都支持 `.selected(Some(index))` 和 `.on_selection_change(...)`。受控时宿主决定显示哪一项，传入 `None` 清空。回调在指针或键盘移动光标时给出候选项，清空时给出 `None`。桑基图按节点序号和节点 ID 定位，雷达图按辐条定位。笛卡尔图可将回调中的 `Option<ChartActivation>` 传回 `.selected_mark(...)`。指针命中具体图形时，`series` 为原始系列下标，`series_id` 标识系列，`row_id` 取该系列的点键。键盘定位整行。需要在重排和隐藏后保持选中时，为每个系列和数据点提供稳定标识。

十种图表都支持 `.on_activate(|item, window, cx| { ... })`。点击图形，或在已有光标时按 Enter、空格，宿主会收到 `ChartActivation`。悬停和方向键只更新光标。`index` 是从零开始的原始行号（组合图取当前展示的时间轴并集位置），过滤空扇区和空分段后仍然有效。`row_id` 是 `.row_id(...)` 提供的标识。点击柱子或散点时 `series` 为对应的序列下标，`series_id` 返回稳定系列标识，键盘按分类激活时两者为 `None`。见[点击月份查看构成](../examples/gallery/src/pages/chart/example.rs)。

有数据且开启交互的绘图区是一个 Tab 停靠点。表格已有行级键盘操作时，可用 `.tab_stop(false)` 让 Tab 跳过绘图区，同时保留指针和点击。额外开启交互图例时，每个图例按钮也可以单独聚焦。聚焦后，竖直分类轴使用上下方向键，水平分类轴使用左右方向键逐个移动光标。Home 和 End 跳到两端，Esc 隐藏光标。Esc 以按键绑定的方式注册在图表自己的上下文里，所以图表放在对话框或其他绑定了 Esc 的层里时，第一次 Esc 只隐藏光标，没有光标时才继续向外传递。键盘聚焦时，图表外侧显示一圈焦点环。键盘光标在失去焦点时隐藏。当前分类会作为活动后代报告给辅助技术，内容形如「三月: 桌面端 237, 移动端 120」。`.interactive(false)` 关闭光标和提示框，此时图表是一张带名称的图片，不参与 Tab 遍历。没有数据的图表同样如此。关联视口且只有可见区间为空时，图表保留焦点以便退出该区间。

`CandlestickChart` 复用同一套坐标轴和 `.label(...)`，每个分类用 `.open(...)`、`.high(...)`、`.low(...)` 和 `.close(...)` 读取四个价格。K 线实体使用直角。收盘高于开盘时用主题的 `success`，低于时用 `destructive`，可用 `.rising(...)` 和 `.falling(...)` 替换。数值轴贴合价格范围，不强制包含零。任一价格缺失时，该分类留空，四个价格都不参与定轴，也不显示价格提示框。提示框和读屏文本依次列出开盘、最高、最低和收盘，这四个词随组件语言切换。

当每个分类在绘图区分到的空间不足一个物理像素时，按分类中心所在的像素列合并绘制，横向柱图则按像素行处理。单序列、统一填充、无目标线且未堆叠的柱图保留从基线到本列最小值和最大值的范围。并排的多序列柱图按每组的序列数预留像素，空间不足时按组聚合。堆叠、带目标线和单序列逐行配色的柱图仍逐项绘制。K 线按列取首个有效开盘价、最高价、最低价和最后一个有效收盘价，涨跌色由这一列的开盘价和收盘价决定。缺失的记录跳过，整列都缺失时留空。提示框、键盘和读屏仍按原始行工作，所以单行的涨跌方向可能与所在列不同。

```rust
PieChart::new("sources", sources)
    .donut()
    .label(|source| source.name)
    .value(|source| source.visits)
```

`PieChart` 从十二点方向顺时针排列各行，数值不是正数的行不绘制。`.donut()` 在中间留出半径 60% 的空心，`.inner_radius(...)` 指定其他比例。图例默认显示。光标所在的扇形向外移出 4 px，提示框显示数值和占比。

`PieChart` 和 `SegmentedBar` 共用 `.label(...)`、`.value(...)` 和 `.fill(...)`。纯色可以直接用 `.color(...)` 设置，和 `.fill(...)` 同时使用时由最后一次调用决定。两者只绘制有限正数，图例、指针命中、键盘导航和读屏占比都使用同一组有效行。

```rust
use treen::{ChartFill, SegmentedBar, theme::ActiveTheme as _};

let theme = cx.theme();
let usage = [
    ("额度内", 50, ChartFill::solid(theme.chart_1)),
    ("超额", 18, ChartFill::solid(theme.destructive)),
];
SegmentedBar::new("usage", usage)
    .label(|row| row.0)
    .value(|row| row.1)
    .fill(|row| row.2)
    .capacity(100)
    .target("额度", 50)
    .legend(true)
```

`SegmentedBar` 从左向右排列各段，默认条高 12 px，图例默认隐藏。整条的刻度上限取各段总和、`.capacity(...)` 指定的容量、`.target(...)` 指定的目标三者中的最大值。上例中，两段分别占总宽的 50% 和 18%，额度标记在中间，余下的 32% 保留轨道底色。未填充区域不触发提示框。若总量超过容量，所有分段仍然可见。

`RadarChart` 的每一行是一条辐条，用 `.label(...)` 读取辐条名称，`.series(...)` 的写法与柱状图相同。所有辐条共用从圆心的零到同一个最大值的刻度，最大值默认取数据之上的整数刻度，可用 `.max(...)` 固定。`.levels(...)` 设置网格圈数，默认 4 圈，可设为 1 至 256 圈，实际绘制时半径每个逻辑像素最多一圈。`.dots()` 标出数据点。某个序列缺值时，轮廓在对应辐条处断开，该序列不填充。首尾辐条仍然相邻，孤立的有效值用圆点标出。

```rust
SankeyChart::new("funnel", links)
    .source(|link| link.from)
    .target(|link| link.to)
    .value(|link| link.amount)
```

`SankeyChart` 的每一行是一条连线，用 `.source(...)` 和 `.target(...)` 读取两端的节点 ID。默认直接显示 ID，也可以用 `.node_label(|id| ...)` 指定显示名。不同 ID 可以使用相同的显示名，切换语言时保留原来的节点选择。如果任一端缺少 ID 或 ID 全为空白，图表会跳过这条连线。数值非有限、数值小于等于零、首尾相同或会形成环路的连线也会被跳过。节点按 ID 合并，按在有效连线中首次出现的顺序取色和接受键盘导航。没有有效连线时，图表不参与 Tab 遍历。节点的列数等于它到源头的最长路径，没有流出的节点放在最后一列。节点高度取流入与流出中较大的一方，同一列内的节点向与其相连的节点靠拢。光标落在节点上，与它相连的连线加深，其余变淡，提示框逐条列出流入和流出。`.node_width(...)` 和 `.node_gap(...)` 调整节点宽度和同列间距。容器过窄时节点自动收窄，为列间连线保留空间。

十种图表都用 `.value_format(...)` 设置数值格式。绘图区里的轴标签、雷达图辐条名称和桑基图节点名称按单行显示，换行符显示为空格。切换到从右向左的布局时，图表保持数据顺序。横向柱状图按 ↑ 和 ↓ 移动到上一项和下一项，其他图表按 ← 和 → 移动。Home 和 End 定位到首尾。

饼图和桑基图先按最大有效值缩放权重，再计算占比与带宽，避免多个大数相加溢出。提示框仍使用原始数值。桑基图在连线输入不变时复用已校验的邻接表，高度和节点间距也不变时复用布局。宽度变化只需重新计算横坐标。

曲线、面积、扇形、雷达多边形和连线的路径在帧之间缓存，只有用来生成它的坐标变化时才重新生成，所以移动光标或滚动页面不会重复细分没有变化的图形。

本版本不包含入场动画、散点图、横向柱状图、连线上的悬停，以及缩放和框选。

### 日期和日期范围

已有日期或区间时可以继续使用 `DatePicker::new(id, value)`。允许留空的单日字段用 `DatePicker::single(id, day, today)`，其中 `day` 是 `Option<NaiveDate>`。区间字段用 `DatePicker::range(id, range, today)`，其中 `range` 是 `Option<(NaiveDate, NaiveDate)>`。宿主按自己的时区提供 `today`。空值时日历从这一天打开，超过上限时定位到上限，均不自动选中日期。

空值时显示当前语言的提示，也可用 `.placeholder("选择交付日期")` 自定义。选中后显示日期或 `.display_value(...)` 指定的文本。注册 `.on_clear(...)` 后，已有值的可编辑日期框会显示清空按钮。清空会关闭日历并将焦点交还日期框，只触发 `on_clear`。见[单日选择示例](../examples/gallery/src/pages/date_picker/mod.rs)。

日历和日期框都支持 `.disabled(true)`。日历整体禁用会取消区间草稿并停止翻页。日期框的 `.read_only(true)` 保留焦点和显示值，关闭已打开的面板，禁止选择或打开快捷选项。切换状态和外部回填均不触发 `on_select`。

`DatePicker` 和 `Calendar` 都支持 `.max_span_days(31)`，起止日计入天数，同一天计为一天。开始日期之后的第 31 个自然日已超限。选择早于起点的日期会重新开始选择。`.disabled_date(|day| ...)` 返回 `true` 时禁用当天，区间中间也不能包含禁用日。日历点击、键盘确认和快捷范围共用这些限制。页面在 `.on_select(...)` 中保存确认的日期并刷新视图。见[报表日期示例](../examples/gallery/src/pages/date_picker/example.rs)。

### 侧边栏导航

侧边栏默认沿用 [shadcn/ui 的菜单配色](https://github.com/shadcn-ui/ui/blob/7d685c2bd1f478c9227ccf762c5724d98d15bbcd/apps/v4/registry/new-york-v4/ui/sidebar.tsx#L476-L481)。悬停、按下和选中时，背景使用 `sidebar-accent`，文字与图标使用 `sidebar-accent-foreground`。

要单独设置悬停配色，可以在[主题颜色](#主题颜色)中添加 `sidebar-hover` 和 `sidebar-hover-foreground`。它们只作用于可用且未选中的菜单项，适用于多级菜单、图标栏和虚拟列表。下面的配置让选中项显示深底白字，悬停项显示浅底深色字。

```json
{
  "colors": {
    "sidebar-accent": "#303033",
    "sidebar-accent-foreground": "#ffffff",
    "sidebar-hover": "#e4e4e7",
    "sidebar-hover-foreground": "#18181b"
  }
}
```

只设置 `sidebar-hover` 时，主题会将悬停背景与侧边栏底色叠加，再从黑白中选出对比度更高的前景色。显式设置的 `sidebar-hover-foreground` 始终优先。单独设置前景色时，悬停背景仍使用 `sidebar-accent`。

宿主保存当前页面和折叠状态，`Sidebar` 负责布局、导航焦点和滚动。下面的视图只依赖 `treen`。

```rust
use treen::{IconName, Sidebar, SidebarItem, prelude::*};

#[derive(Default)]
struct Workspace {
    collapsed: bool,
    page: usize,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggle = Sidebar::toggle_button("toggle", self.collapsed)
            .on_click(cx.listener(|this, _, _, cx| {
                this.collapsed = !this.collapsed;
                cx.notify();
            }));
        let pages = [("files", "文件", IconName::Folder), ("settings", "设置", IconName::Settings)];
        let items = pages.iter().enumerate().map(|(index, &(id, label, icon))| {
            SidebarItem::new(id, label)
                .icon(icon)
                .active(self.page == index)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = index;
                    cx.notify();
                }))
        });
        div().size_full().flex()
            .child(Sidebar::new("nav").collapsed(self.collapsed).header(toggle).items(items))
            .child(div().flex_1().child(pages[self.page].1))
    }
}
```

- 各组、各层共用同一套 ID。使用稳定的业务键，语言切换或搜索结果重排时焦点仍跟随原来的条目。
- `.group(label, items)` 加入标题和一组导航项。`.child(...)` 可穿插自定义 GPUI 元素，保留自己的键盘行为。`.header(...)` 和 `.footer(...)` 固定在滚动区外。
- Tab 进入列表时优先定位当前可用页面。上下键、Home 和 End 仅移动焦点，Enter 或空格执行点击回调。禁用项会被跳过。
- 展开和折叠的默认宽度分别为 `Sidebar::DEFAULT_WIDTH`（256 像素）和 `Sidebar::COLLAPSED_WIDTH`（48 像素）。宽度和组标题使用主题的面板动效时长，默认 200 毫秒。开启「减少动态效果」后立即切换。显式 `.w(...)` 在两种状态下都生效。
- 折叠后保留图标、悬停提示和读屏名称，缺少图标时使用标签的第一个字形簇。组标题在视觉上隐藏，仍可通过读屏访问。宿主负责调整头尾和自定义行的内容。
- 如需从搜索或外部按钮定位页面，可传入 `.track_scroll(&handle)`。调用 `handle.scroll_to_item(index)` 时，按显示顺序计算可见导航项、组标题和自定义行。父项排在已展开的子项之前，收起的子项不占索引。见 [Gallery 的导航实现](../examples/gallery/src/shell/navigation.rs)。

#### 分区样式

侧边栏沿用 shadcn 的分区方式。外框和滚动内容默认没有内边距，头部、每个分组和底部各有 `space.s8` 的内边距（默认 8 像素）。相邻分组之间默认也留出 `space.s8`。外框继续用 `.p(...)`、`.bg(...)` 等方法设置。

下面把头部、内容和底部的内边距设为 `space.s12`（默认 12 像素），清除分组的默认内边距以免叠加，再给“项目”组单独加上背景和内边距。

```rust
use treen::{Sidebar, SidebarItem, prelude::*};

let t = cx.theme();
let sidebar = Sidebar::new("workspace")
    .header("工作区")
    .header_style(|s| s.p(t.space().s12).border_b_1().border_color(t.sidebar_border))
    .content_style(|s| s.p(t.space().s12).gap(t.space().s8))
    .group_style(|s| s.p_0())
    .group("文件", [SidebarItem::new("photos", "照片")])
    .group_with_style("项目", [SidebarItem::new("report", "周报")], |s| {
        s.p(t.space().s4).rounded(t.radius().r8).bg(t.background)
    })
    .footer("设置")
    .footer_style(|s| s.p(t.space().s12));
```

同一区域可多次设置，后一次只覆盖指定的属性。`.group_style(...)` 对所有分组生效，`.group_with_style(...)` 的局部样式始终优先，范围包括组标题和已展开的子项。组内行距用 `.group_style(|s| s.gap(...))`，分组之间的间距用 `.content_style(|s| s.gap(...))`。

直接使用 `.item(...)`、`.items(...)`、`.child(...)` 的平铺列表以及 `Sidebar::virtualized` 都可通过 `.content_style(|s| s.p(cx.theme().space().s8))` 添加内边距。虚拟列表支持头部、内容和底部样式。

#### 行尾元素

`SidebarItem::suffix` 把图标等可克隆的元素放在文字之后、展开箭头之前。自定义布局或需要读取当前主题时，用 `.suffix_fn(...)` 在绘制该行时构建任意 GPUI 元素。图标栏和已收起的子项都不会执行构建函数。普通列表、虚拟列表和独立的 `.into_button(...)` 共用这套行为。

```rust
use treen::{Icon, IconName, Sidebar, SidebarItem, prelude::*};

let sidebar = Sidebar::new("sections").items([
    SidebarItem::new("general", "通用").suffix(Icon::new(IconName::Check)),
    SidebarItem::new("access", "权限").disabled(true).suffix(Icon::new(IconName::Lock)),
    SidebarItem::new("files", "文件")
        .suffix_fn(|_, cx| div().size(px(6.)).rounded_full().bg(cx.theme().destructive)),
]);
```

`.badge(...)`、`.suffix(...)` 和 `.suffix_fn(...)` 共用一个位置，以最后一次调用为准。数字徽标会作为读屏描述，替换它也会清除旧描述。点击普通图标会触发该行，行尾的 `Button` 可以独立响应。锁图标只表达状态，阻止导航还需要 `.disabled(true)`。

#### 多级导航

在 `Sidebar::new` 中，用 `SidebarItem::child` 添加一个子项，用 `.children(...)` 追加多个子项。子项可以继续嵌套。下面的“工作区”整行都可以展开和收起。“文件”本身有页面，点击文字打开页面，点击右侧箭头单独切换子项。见 [Gallery 三级导航示例](../examples/gallery/src/pages/sidebar.rs)。

```rust
use treen::{Sidebar, SidebarItem};

let files = SidebarItem::new("files", "文件")
    .default_expanded(true)
    .on_click(|_, _, _| println!("Files"))
    .children([
        SidebarItem::new("photos", "照片").on_click(|_, _, _| println!("Photos")),
        SidebarItem::new("videos", "视频").on_click(|_, _, _| println!("Videos")),
    ]);
let sidebar = Sidebar::new("nav").item(
    SidebarItem::new("workspace", "工作区").default_expanded(true).child(files),
);
```

默认通过缩进和箭头区分层级。需要竖向引导线时，在侧边栏上设置 `Sidebar::new("nav").indent_guides(true)`，线条使用主题的 `sidebar-border` 颜色。Gallery 示例底部的“缩进引导线”开关可以直接切换两种样式。

分支默认收起。`.default_expanded(true)` 只设置初始值，之后组件按 ID 记住每个分支的选择。收起外层分支或切换到图标栏时保留内部展开状态。图标栏只显示顶层条目。当前页面被隐藏时，最近的可见父项高亮，页面选择保持不变。

宿主需要从路由同步展开状态时，传入 `.expanded(self.open)` 和 `.on_expanded_change(...)`。回调接收建议值，宿主可以接受或拒绝，直接回填不会触发回调。

```rust
SidebarItem::new("files", "文件")
    .expanded(self.open)
    .on_expanded_change(cx.listener(|this, &open, _, cx| {
        this.open = open;
        cx.notify();
    }))
    .child(SidebarItem::new("photos", "照片"))
```

整个导航列表共用一个 Tab 停靠点。按 → 展开当前分支，再按一次进入首个可用子项。按 ← 收起当前分支，或从叶子和已收起的分支返回可用父项。从右向左布局时左右键互换。收起分支导致焦点所在行隐藏时，焦点回到最近的可见可用父项。

#### 等高长列表

几百个项目共用一种行高时，可以使用 [`Sidebar::virtualized`](../crates/ui/src/sidebar/mod.rs)。将条目保存在视图中，渲染时只克隆 `Rc`。切换页面用 `.active_index(i)`，它会覆盖各行的 `.active(...)`。省略这一项时沿用行上的标记。无效索引不会选中页面，Tab 会落到第一个可用项。

```rust
use treen::{IconName, Sidebar, SidebarItem, prelude::*};
use std::rc::Rc;

struct Projects {
    rows: Rc<[SidebarItem]>,
    current: usize,
}

impl Projects {
    fn new(cx: &mut Context<Self>) -> Self {
        let rows = (0..500usize)
            .map(|i| {
                SidebarItem::new(i, format!("项目 {}", i + 1))
                    .icon(IconName::Folder)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.current = i;
                        cx.notify();
                    }))
            })
            .collect();
        Self { rows, current: 0 }
    }
}

impl Render for Projects {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Sidebar::virtualized("projects", self.rows.clone())
            .accessibility_label("项目")
            .active_index(self.current)
    }
}
```

例子中的编号固定。真实数据会增删、重排时，给 `SidebarItem::new` 传稳定的业务 ID，按新顺序更新选中索引。数据、文案或禁用状态变化时替换条目集合。按原 ID 保留焦点，手动滚动后屏幕外的焦点行仍能接收回车。

列表初次挂载和更换集合时需要遍历全部条目。主题改变中号控件高度时，可沿用原来的 `Rc`。列表会更新行高估计，保留已有焦点和可用的滚动位置。正常滚动时只创建可见按钮和必要的焦点按钮。可在 [Gallery 的 500 个项目示例](../examples/gallery/src/pages/sidebar.rs)里试用。

两种侧栏共用头尾、折叠、宽度和主题。多级导航、分组、任意子元素以及外部 `ScrollHandle` 由普通 `Sidebar::new(...)` 提供。虚拟列表只显示一级条目，自行维护滚动位置，返回类型为 `VirtualSidebar`，可直接用于 GPUI 布局。

### 分栏、折叠和滑块

[阅读器示例](../examples/gallery/src/pages/resizable/example.rs)只依赖工作区的 `treen`，可在仓库根目录运行 `cargo run -p treen-gallery --example reading`。宿主在回调里接受新值并调用 `cx.notify()`。如果宿主拒绝更新，组件仍显示传入的值。

| 组件 | 宿主提供 | 回调 | 约定 |
| --- | --- | --- | --- |
| [Resizable](../crates/ui/src/resizable/mod.rs) | 两个面板、`position(Pixels)` | `on_resize` 收到 `&Pixels` | 为第二栏留出 `min_secondary`，再限制首栏。缩窄窗口不改首选宽度 |
| [ResizableGroup](../crates/ui/src/resizable/group.rs) | 带稳定 ID 的 `ResizablePanel` 列表 | `on_resize` 收到按声明顺序排列的 `&[f32]` | `fixed` 固定像素数，`weight` 按比例分配余量，`limits` 约束尺寸。隐藏和固定项保留权重与下标 |
| [Collapsible](../crates/ui/src/collapsible/mod.rs) | `open(bool)`、标题和子元素 | `on_open_change` 收到 `&bool` | `icon` 加前置图标，`trigger` 替换整个按钮内容，仍由组件处理激活和焦点 |
| [Accordion](../crates/ui/src/accordion/mod.rs) | 每项的唯一键、标题和 `open(bool)` | `on_change` 收到按显示顺序排列的 `&[SharedString]` | 默认仅展开第一项标记为打开的条目，可全部关闭。`multiple(true)` 支持多开，`collapsible(false)` 保留至少一项 |
| [Slider](../crates/ui/src/slider/mod.rs) | `Slider::new(id).value(v)` 或 `Slider::between(id, [low, high])` | `on_change` 和 `on_commit` 分别接收 `&f64` 或 `&[f64; 2]`，取决于滑块数量 | 默认范围 0 到 100，步长 1。从下限计步，可以到达上限。区间两端升序排列，拖动时互不穿越 |

#### 分栏

[双栏和多栏示例](../examples/gallery/src/pages/resizable/mod.rs)都可用 `axis(Axis::Vertical)` 改为上下布局。为分栏提供可用空间和有意义的分隔条名称。方向键每次移动 8 像素，Home 和 End 移至两端。双栏默认首选宽度为 240 像素，用 `.collapsed(collapsed, px(48.))` 收起后仍能恢复。多栏可用 `.panels(iter)` 动态添加，用 `.visible(false)` 暂时隐藏。回调的切片包含全部声明项，更新时应保存整组权重。各栏最小尺寸之和超出父容器时，超出部分会被裁剪，窄窗口可主动隐藏次要栏。

#### 折叠区与手风琴

[自定义按钮](../examples/gallery/src/pages/collapsible.rs)或[分区标题](../examples/gallery/src/pages/accordion.rs)使用非交互内容，初始文字保留为无障碍名称。Enter 或空格激活，手风琴还支持上下键、Home 和 End。各可用标题独立进入 Tab 顺序，面板内的按键由子控件处理。禁止全部收起时，若宿主未选中任何项，会显示第一个可用项。整组 `.disabled(true)` 禁用标题，保留已展开面板的交互。

收起时默认卸载内容。耗时的子元素可以用 `.when(open, ...)` 按需构造。要保留控件的局部布局状态，可用 `.keep_mounted(true)` 并持续传入子元素。隐藏的内容不参与 Tab 导航和无障碍树。需要跨卸载保留的业务数据仍由宿主保存。高度动画默认开启，支持 `.animated(false)`，也遵循宿主的减少动态效果设置。

#### 手风琴尺寸、样式和布局方向

`Accordion`、`AccordionItem` 和 `Collapsible` 都实现 `Sizable`。默认使用主题的中号尺寸，`.xsmall()`、`.small()` 和 `.large()` 可切换预设。`.with_size(px(44.))` 指定标题最小高度，文字换行时仍可增高。单项显式指定的尺寸优先于整组设置，与调用先后无关。

```rust
use treen::{Accordion, AccordionItem, LayoutDirection, gpui::FontWeight, prelude::*};

fn settings(open: bool, cx: &App) -> Accordion {
    let t = cx.theme();
    Accordion::new("settings")
        .small()
        .direction(LayoutDirection::Rtl)
        .item(AccordionItem::new("sync", "المزامنة")
            .large()
            .open(open)
            .rounded_md()
            .bg(t.muted)
            .title_style(|s| s.px_3().font_weight(FontWeight::SEMIBOLD))
            .hover(|s| s.bg(t.secondary_hover()))
            .content_style(|s| s.p_3().text_sm())
            .child("كل ساعة"))
}
```

在视图中给返回值绑定 `.on_change(...)`，由宿主更新 `open`。完整用法见 [Gallery](../examples/gallery/src/pages/accordion.rs)。`AccordionItem` 的 GPUI 样式作用于标题和正文构成的整个分区。`title_style` 作用于整行触发器，`hover` 替换可用标题的默认悬停样式，`content_style` 作用于面板。上例导入的 `prelude::*` 已包含 `FluentBuilder`，可直接用 `.when(...)` 按状态设置外观。

宿主可调用 `LayoutDirection::Rtl.set_global(cx)` 设置应用默认方向，或用 `.direction(LayoutDirection::Ltr)` 单独覆盖。默认从左到右。手风琴与折叠区会镜像前置图标和折叠箭头，正文按起始边对齐。方向切换不改变展开键、上下键顺序或语言。宿主提供的自定义布局、原生 GPUI 容器和其余组件不会自动镜像。

#### 滑块

[区间示例](../examples/gallery/src/pages/slider.rs)用 `on_change` 更新预览，用 `on_commit` 执行一次提交。未绑定 `on_change` 时控件不可调。鼠标或触摸正常结束时触发提交，取消拖动不会提交，也不会回滚宿主已接收的预览。键盘和辅助操作仅在值发生变化时提交。方向键移动一步，Page Up 和 Page Down 移动十步，Home 和 End 移至当前端点的限值。默认从左或下开始，`.reversed(true)` 改为从右或上开始。区间的两个端点可分别用 Tab 聚焦。

## 动画与过渡

组件根据宿主传入的状态决定目标。点击、键盘操作和辅助技术触发请求，宿主回填后开始过渡。中间帧只改变显示值，不重复调用业务回调。例如 [Progress](../crates/ui/src/progress/mod.rs) 立即把实际百分比交给读屏，填充宽度再逐帧变化。

`treen::Transition`、`treen_ui::Transition` 和 `treen_base::Transition` 指向[同一个类型](../crates/base/src/motion/transition.rs)。自绘控件可以只依赖 Base，直接传入 `Duration`。使用 Treen 主题时，通过 `cx.theme().motion_tokens()` 读取[时长与曲线](../crates/theme/src/motion/mod.rs)。

| 需要的行为 | 接口 | 用法 |
|---|---|---|
| 目标会变化，按指定时长到达 | `Transition::sample` | 对数字、`Pixels`、颜色等实现了 GPUI `Interpolate`、`Copy` 和 `PartialEq` 的值采样。[通知位置](../crates/ui/src/notification/view.rs) 直接使用像素。 |
| 多个属性同步或分段运行 | `Transition::phase` | 每帧采样一次，返回 GPUI `AnimationPhase`。布尔值对应 0 和 1，也可传入数值阶段。对每个属性单独指定区间和端点。 |
| 首次显示时从隐藏状态入场 | `Transition::visibility` | 传入可见目标和退场时长计算函数。保留元素直到退场结束，可在中途反向。 |
| 一组元素依次淡入和上移 | [`begin_entrance`、`rise_in`](../crates/ui/src/animation/entrance.rs) | 每帧用同一开始时间登记这组元素，按绘制顺序加入。窗口交错绘制时用 `rise_in` 明确归属。 |
| 反向时保留速度 | GPUI `AnimationExt::with_spring` | 使用 `SpringAnimation::new(cx.theme().motion_tokens().spring_move)` 设置弹簧。[TabBar](../crates/ui/src/tabs/mod.rs) 的位置和宽度可以分别改目标。 |
| 固定入场、串联、循环 | GPUI `with_animation`、`with_animations` | 直接用 `Animation` 设置时长、缓动、同步循环或分步播放。只改变 SVG 的变换时，参考 [Spinner](../crates/ui/src/spinner/mod.rs)。 |
| 减少动效时需要确定的终态 | [`treen::animated`](../crates/ui/src/animation/mod.rs) | 普通播放委托给 GPUI。减少动效时直接传入 `1.0`，跳过缓动，循环也一样。需要循环停在起点并应用缓动时，使用 GPUI `with_animation`。 |

在 `render` 中按用途读取主题时长。给同一作用域里的各条过渡分配稳定且不同的 ID。列表中可使用 `(item_id, "width")`，让状态跟随条目。共同变化的属性复用同一个进度。以下代码同时控制容器的高度和内容的透明度。

```rust
use treen::{Transition, gpui::ease_in_out, prelude::*};

let phase = Transition::new(cx.theme().motion_tokens().duration_enter)
    .with_easing(ease_in_out)
    .phase("schedule", self.enabled, window, cx);
let height = phase.interpolate_between_clamped(0.0..=0.75, px(0.), cx.theme().controls().md.height);
let opacity = phase.interpolate_between_clamped(0.25..=1.0, 0., 1.);
```

区间应用在缓动后的进度上。高度先变化，到 0.75 时到达终值。透明度从 0.25 起变化。需要按时间精确划分阶段时使用默认的线性曲线。运行 `cargo run --locked -p treen-gallery --example transition` 可查看[完整示例](../examples/gallery/src/pages/switch/example.rs)，也可在 Gallery 的 Switch 页复制。

`sample` 和 `phase` 首次采样直接采用目标。改目标时，先用上一段的时长和曲线算出当前位置，再用新参数开始下一段。仅改变时长或曲线不会重启正在播放的过渡。持续渲染到结束才能展示退场，移除元素后重新挂载会重新初始化。零时长或开启减少动效会清除未完成的过渡，立即显示目标，并停止为它请求后续帧。

传给 `sample` 的目标应能与自身判等。遇到 `f32::NAN` 时会原样返回，不为该值继续请求帧。下一个有效值按首次采样处理。调用方负责给布局和绘制传入有效数值。

`visibility` 首次入场从隐藏状态开始。在退场开始时，时长计算函数接收当前配置的时长和限制在 0 到 1 之间的可见比例。通知用 `|time, _| time` 对齐队列移除期限。对话框用 `|time, shown| time.mul_f32(shown)` 按已显示的比例缩短退场。返回零时立即隐藏。Sheet 关闭后立即释放内容。业务回调不等待动画结束。

## 资源目录

- [内置图标](../examples/gallery/src/pages/icon.rs)无需注册。应用自己的单色 SVG 可以通过 `Icon::from_svg` 传入。
- 用 GPUI 的 `img()` 显示[多色 SVG 和位图](../examples/gallery/src/pages/image.rs)，用 Treen 的 `Avatar` 显示[头像](../examples/gallery/src/pages/avatar.rs)。
- 要[注册应用资源目录](../README.md#icons-and-images)，先启用 `embed`，再在启动时调用 `.with_assets(treen::assets!("assets"))`。已有 `AssetSource` 的应用可以继续使用自己的资源系统。
