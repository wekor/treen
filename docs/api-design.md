# Treen 应用接入指南

[快速开始](../README.md#quick-start) · [已有应用](#迁移已有应用) · [组件用法](#业务交互) · [回调与回填](#回调与回填) · [动画](#动画与过渡) · [资源](#资源目录)

## 开窗

和 [Gallery](../examples/gallery/Cargo.toml) 一样，应用只需依赖 [`treen`](../src/lib.rs)。通过 `treen::gpui` 使用 GPUI 原生布局、事件和窗口类型，通过 `treen::{Button, Input}` 等导入组件。两者使用同一份 GPUI，原生元素与组件可以直接嵌套。

写视图时，用 `use treen::{Button, prelude::*};` 按名称导入组件和常用接口。`div()` 负责布局，普通文字可以直接传给 `.child("正文")`。需要统一的正文、标题或辅助文字样式时，导入 `Typography`，使用 `Typography::body(...)`、`Typography::heading(...)` 或 `Typography::muted(...)`。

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

两套预设各有 38 个内置颜色，沿用 [shadcn/ui Neutral](https://ui.shadcn.com/r/colors/neutral.json) 的命名，保留 `destructive-foreground` 并补充成功、警告和信息三组颜色。

| 用途 | 内置键 |
| --- | --- |
| 页面、卡片、浮层 | `background`、`foreground`、`card`、`card-foreground`、`popover`、`popover-foreground` |
| 主操作、次操作、弱化内容、交互强调 | `primary`、`primary-foreground`、`secondary`、`secondary-foreground`、`muted`、`muted-foreground`、`accent`、`accent-foreground` |
| 状态 | `destructive`、`destructive-foreground`、`success`、`success-foreground`、`warning`、`warning-foreground`、`info`、`info-foreground` |
| 边框、输入框、焦点环 | `border`、`input`、`ring` |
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
| 处理表单输入 | [校验与只读](#表单和只读输入) · [选项刷新](#自定义选项和异步刷新) · [日期范围](#日期范围) |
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

### 键盘与焦点

给 `Button`、`Pressable` 和折叠侧栏项设置提示后，键盘聚焦时显示提示。按 Esc 先收起提示，焦点留在触发器上，再按 Esc 交给外层弹窗。`Pressable` 可以用 `tooltip_with_key` 在内容键改变时重建键盘提示。普通 GPUI `div` 上的悬停提示仍由 GPUI 控制。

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

### 日期范围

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
