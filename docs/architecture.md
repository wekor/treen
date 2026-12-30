# Treen 架构与贡献指南

[各库职责](#各库职责) · [生命周期](#生命周期) · [组件内部](#组件内部) · [共享行为](#共享行为) · [动画](#动画) · [添加一个组件](#添加一个组件) · [逐个验收组件](#逐个验收组件) · [测试与基准](#测试与基准)

## 各库职责

应用依赖 [`treen`](../src/lib.rs)，从根模块按名称导入组件，用 `prelude::*` 引入常用布局和扩展 trait。接入步骤见[应用指南](api-design.md)。

| 修改内容 | 位置 | 边界 |
| --- | --- | --- |
| 交互与状态 | [treen-base](../crates/base/src/lib.rs) | 处理键盘、指针、焦点、文本编辑和无障碍语义，独立于主题和原生窗口后端。 |
| 组件与窗口 | [treen-ui](../crates/ui/src/lib.rs) | 组合 Base 行为和 GPUI 元素，负责布局、样式、组件文案及快捷键。 |
| 设计参数 | [treen-theme](../crates/theme/src/lib.rs) | 定义颜色、字体、尺寸和动效。渲染时读 `cx.theme()` 和 `cx.reduce_motion()`。 |
| 内置资源 | [treen-assets](../crates/assets/src/lib.rs) | 维护 [SVG 与许可](../crates/assets/icons/)和[图标名称](../crates/assets/src/icon.rs)。内置图标无需宿主注册。 |
| 示例应用 | [Gallery](../examples/gallery/src/main.rs) | 通过 `treen` 的公开接口演示组件，用本地数据维护示例状态。 |

宿主负责选择平台、语言、[主题](../README.md#customize-the-theme)和[应用资源](../README.md#icons-and-images)，保存业务数据与用户偏好。库代码不依赖 Gallery。工作区成员通过 [Cargo.toml](../Cargo.toml) 中的 `[workspace.dependencies]` 共享内部依赖。

## 生命周期

- 应用只注册一次共享服务。先确定主题和语言，再由宿主选择是否预热首屏字体。窗口的根字号应在业务构造器执行前就位，后续渲染时仍需跟随主题变化。
- 在需要某项功能时创建它的状态。需要跨渲染保留的编辑内容由所属视图持有。[Gallery](../examples/gallery/src/pages/mod.rs) 在首次显示预览时创建编辑器，切换到代码和返回时沿用同一个实体。
- 元素可能只被测量或被父组件丢弃。不要在构造时消耗定位请求或改写已显示内容的状态。[虚拟列表](../crates/base/src/scroll/virtual_list.rs) 等视口确定后才同步行数并处理跳转。
- 确定状态归属时一并确定释放时机。[弹层](../crates/ui/src/overlay/layers.rs) 按根视图隔离，通知跟随窗口。根视图替换、旧实体延迟释放和窗口关闭都应有测试，尤其要检查延迟回调能否影响新页面。

## 组件内部

组件默认样式主要参考 [shadcn/ui](https://ui.shadcn.com/)。基础配色沿用 [Neutral](https://ui.shadcn.com/r/colors/neutral.json)，[图表](api-design.md#图表)默认使用 Blue 色阶，按钮变体参考 [Base Nova](https://ui.shadcn.com/r/styles/base-nova/button.json)。侧边栏的悬停和选中默认共用 `sidebar-accent` 与 `sidebar-accent-foreground`。Kit 和 Zed 可用于对照桌面交互和性能。

组件默认使用主题间距。应用可以在支持 `Styled` 的元素上直接设定 GPUI 尺寸，也可以在侧边栏等复合组件上[单独调整内部区域](api-design.md#分区样式)。宿主自定义的颜色与内置颜色都写入 `colors`。更新公开接口时，同步更新应用示例和[迁移说明](api-design.md#迁移已有应用)，移除旧入口。

UI 组件从 `crates/ui/src/<name>/mod.rs` 进入。小组件只需一个文件，独立的渲染、样式或状态逻辑可放在同目录下。辅助模块可直接使用 `name.rs`，拆分后改用 `name/mod.rs`，避免两种入口并列。

Base 从 [lib.rs](../crates/base/src/lib.rs) 注册按键并导出公共接口。独立控件直接放在 `crates/base/src/` 下。职责单一时保留同名单文件，例如 [field.rs](../crates/base/src/field.rs)。拆分后使用同名目录，由 `mod.rs` 定义状态和公开接口。

独立接入 Base 和通过 [UI 初始化窗口](../crates/ui/src/surface/keyboard.rs) 共用默认键位的安装逻辑。两层分别检查 GPUI 原始键表里的内部动作，避免把宿主屏蔽的按键当成尚未注册的默认键。UI 负责窗口遍历、上下文菜单和通知的默认键位。宿主规则保留原顺序，在相同上下文深度优先。

模块内按职责拆分文件。数据模型放在 `model.rs`，独立的键盘和指针逻辑分别放在 `keys.rs` 和 `pointer.rs`。多种输入方式共同控制焦点和弹层时，可以像 [Select](../crates/base/src/select/interaction.rs) 一样把相关逻辑放在 `interaction.rs`。

多个控件共用的逻辑留在对应的共享模块里。例如 [menu](../crates/base/src/menu/) 管理菜单层级和选择，[overlay](../crates/base/src/overlay/) 处理弹层的锚点与翻转。[navigation/tree.rs](../crates/base/src/navigation/tree.rs) 管理侧边栏导航分支，[tree/model.rs](../crates/base/src/tree/model.rs) 管理树控件的节点与可见行。

普通树直接用 `TreeState::new(cx).items(items)`。同步全量更新用 `set_items(items, cx)`，每次重建节点和 ID 索引，复用容量合适的缓冲区。清空树时释放全部模型存储。可见行单独分配，换成大部分目录折叠的树时也能释放多余的行索引。

添加子节点时，非空目录累计子树的节点数和初始可见行数。安装时只需汇总根目录的计数，就能为整个模型预留空间。按前序写入节点时同时建立 ID 索引，记录每个分支的结束位置。生成可见行时直接跳过折叠分支，按 ID 定位隐藏节点时仍可沿父链展开。节点 ID 应在整棵树中唯一。

数据量大时，宿主可以在 GPUI 的 `cx.background_spawn` 中同时生成节点和构建 `TreeModel`。模型不持有窗口、焦点或滚动状态。首次展示前准备好的模型通过 `TreeState::from_model(model, cx)` 创建控件。已有控件通过 `set_model(model, cx)` 直接接收模型。两种更新方式都沿用焦点和滚动句柄，清空选择。

[设备树示例](../examples/gallery/src/pages/tree/devices.rs) 只加载一次，任务通过弱引用更新原来的树。需要反复刷新的宿主应在新请求开始时取消旧的回写任务，或在结果返回时检查请求版本。请求次序和加载提示由宿主管理。

以 Button 为例，修改按钮的外观和行为时按下表定位。

| 修改内容 | 文件 |
| --- | --- |
| 构造参数、标签、图标和事件接口 | [button/mod.rs](../crates/ui/src/button/mod.rs) |
| 图标与文字的排列、加载状态和焦点环的绘制 | [button/view.rs](../crates/ui/src/button/view.rs) |
| 主按钮、危险按钮等变体在悬停、按下和选中时的配色 | [button/variant.rs](../crates/ui/src/button/variant.rs) |
| 复制到剪贴板和复制后的短暂反馈 | [button/copy.rs](../crates/ui/src/button/copy.rs) |
| 按钮渲染和交互测试 | [button/tests.rs](../crates/ui/src/button/tests.rs) |
| 按钮、链接和可点击行的键盘激活与无障碍行为 | [base/src/interaction/pressable.rs](../crates/base/src/interaction/pressable.rs) 和[行为测试](../crates/base/src/interaction/tests/pressable.rs) |
| Gallery 中的示例和交互反馈 | [pages/button.rs](../examples/gallery/src/pages/button.rs) |

## 共享行为

同一类交互由 Base 处理，组件决定怎样呈现。以勾选操作为例，[Pressable](../crates/base/src/interaction/pressable.rs) 处理激活，[toggle](../crates/base/src/choice/toggle.rs) 根据当前状态计算下一次请求值，[Checkbox](../crates/ui/src/checkbox/mod.rs) 和 [Switch](../crates/ui/src/switch/mod.rs) 各自绘制。宿主在[回调](api-design.md#回调与回填)中接受或拒绝更新。

| 任务 | 共享实现 | 使用位置 |
| --- | --- | --- |
| 方向键与焦点 | [按键转为 Step](../crates/base/src/interaction/keys.rs)、[模态焦点范围](../crates/base/src/overlay/modal.rs) | [窗口键盘遍历](../crates/ui/src/surface/keyboard.rs)、[手风琴](../crates/ui/src/accordion/mod.rs) |
| 虚拟导航与滚动 | [导航焦点](../crates/base/src/navigation/virtual_navigation.rs)、[可见行](../crates/base/src/scroll/virtual_list.rs)、[滚动位置](../crates/base/src/scroll/target.rs) | [侧边栏](../crates/ui/src/sidebar/mod.rs)、[表格分页](../crates/ui/src/table/data_table/page.rs) |
| 输入与日期 | [文本编辑](../crates/base/src/input/)、[日期选择规则](../crates/base/src/calendar/model.rs) | [编辑器](../crates/ui/src/text_editor.rs)、[日历](../crates/ui/src/calendar/mod.rs)、[日期框](../crates/ui/src/date_picker/mod.rs) |
| 表单字段 | [标签焦点、嵌套作用域和无障碍属性](../crates/base/src/field.rs) | [字段布局、提示和错误文案](../crates/ui/src/field/mod.rs) |
| 选项列表 | [选择与过滤](../crates/base/src/select/model.rs)、[触发器、焦点、关闭和键盘导航](../crates/base/src/select/interaction.rs)、[选项交互](../crates/base/src/select/options.rs) | [触发器外观、菜单尺寸和自定义内容](../crates/ui/src/select/view.rs) |
| 数据表格 | [表格语义](../crates/base/src/table/mod.rs)、[行导航与过期事件检查](../crates/base/src/table/navigation.rs)、[虚拟列的焦点保持](../crates/base/src/table/focus.rs) | [数据和回调](../crates/ui/src/table/data_table/mod.rs)、[列宽与可见范围](../crates/ui/src/table/data_table/layout.rs)、[行渲染](../crates/ui/src/table/data_table/page.rs) |
| 消息与进度 | [角色、播报和进度值](../crates/base/src/feedback.rs)、[通知队列与焦点返回](../crates/base/src/toast.rs) | [提示](../crates/ui/src/alert/)、[通知](../crates/ui/src/notification/)、[进度条与进度环](../crates/ui/src/progress/)、[加载指示器](../crates/ui/src/spinner/) |
| 指针与触摸拖动 | [拖动生命周期](../crates/base/src/interaction/drag.rs)、[面板尺寸](../crates/base/src/resize/panels.rs)、[滑块刻度](../crates/base/src/slider/scale.rs)和[输入](../crates/base/src/slider/mod.rs) | [分栏](../crates/ui/src/resizable/mod.rs)、[滑块](../crates/ui/src/slider/mod.rs) |
| 窗口与弹层 | [窗口初始化](../crates/ui/src/surface/mod.rs)、[订阅清理](../crates/ui/src/surface/registration.rs)、[弹层顺序与焦点恢复](../crates/ui/src/overlay/) | [对话框](../crates/ui/src/dialog/)、[抽屉](../crates/ui/src/sheet/)、[通知](../crates/ui/src/notification/) |
| 命令面板 | [查询、过滤和高亮](../crates/base/src/command/mod.rs)、[搜索框按键、列表语义和指针](../crates/base/src/command/rows.rs) | [条目与对话框入口](../crates/ui/src/command/mod.rs)、[搜索框、分组标题和行的外观](../crates/ui/src/command/view.rs) |
| 图表 | [数值轴、分类轴、堆叠和平滑曲线](../crates/base/src/chart/axis.rs)、[可替换比例尺及精确数值归一化](../crates/base/src/chart/scale.rs)、[圆周分割](../crates/base/src/chart/polar.rs)、[桑基图布局](../crates/base/src/chart/sankey.rs)、[光标、方向键和活动后代](../crates/base/src/chart/mod.rs)、[共享视口的缩放、平移和框选](../crates/base/src/chart/viewport.rs) | [各图表的构造接口](../crates/ui/src/chart/mod.rs)、[仪表盘中的独立图表视图](../crates/ui/src/chart/view.rs)、[独立数据源和分块极值索引](../crates/ui/src/chart/data.rs)、[组合图层和稀疏时间轴](../crates/ui/src/chart/plot/layers.rs)、[跨视口线段与邻点](../crates/ui/src/chart/plot/edges.rs)、[联动光标和视口绘制](../crates/ui/src/chart/plot/link.rs)、[缓存外的提示和标记](../crates/ui/src/chart/plot/inspection.rs)、[自定义图层与区域命中](../crates/ui/src/chart/plot/custom.rs)、[独立坐标轴和路径](../crates/ui/src/chart/primitives.rs)、[纯色与斜纹](../crates/ui/src/chart/fill.rs)、[独立绘图、共用布局和指针跟踪](../crates/ui/src/chart/element.rs)、[图例、自定义提示框和路径缓存](../crates/ui/src/chart/parts.rs)、[横向与竖向柱图、折线、面积和 K 线的布局](../crates/ui/src/chart/plot.rs)与[参考线与图形绘制](../crates/ui/src/chart/plot/paint.rs)、[饼图](../crates/ui/src/chart/pie.rs)与[横向分段条](../crates/ui/src/chart/segments.rs)共用[占比、图例和选择](../crates/ui/src/chart/slices.rs)、[雷达图](../crates/ui/src/chart/radar.rs)、[桑基图的节点 ID、显示名和绘制](../crates/ui/src/chart/flow.rs) |
| 多级菜单 | [层级和焦点恢复](../crates/base/src/menu/mod.rs)、[键盘导航](../crates/base/src/menu/keys.rs)、[悬停与指针路径](../crates/base/src/menu/pointer.rs) | [下拉菜单](../crates/ui/src/menu/dropdown.rs)、[右键菜单](../crates/ui/src/menu/context_menu.rs) |

两种菜单分别处理触发方式和定位。每个打开的菜单拥有一个 `MenuState` 和一个焦点句柄。Base 通过 `MenuPanel` 直接读取各层的可用项、名称和子菜单标记，每层只保存一份条目。[UI 交互处理](../crates/ui/src/menu/interaction.rs)按需构建子菜单、调度计时器并派发命令。[共用视图](../crates/ui/src/menu/view.rs)负责绘制各层和标记当前活动项。

普通容器、树行和编辑器共用[上下文菜单入口](../crates/ui/src/menu/context_menu.rs)。键盘打开时由 `MenuState` 选择首个可用项。树行通过 `TreeState::actionable_entry` 核对可见位置、稳定标识和禁用状态。编辑器复用已有文本布局确定插入点，菜单和命令执行都由 `TextState::can_perform` 判断剪贴板操作权限。

两个选择器共用[弹层定位和入场效果](../crates/ui/src/overlay/popup.rs)，各自传入主题时长。日期预设的单日或范围类型、日期限制由 `DateLimits::allows_preset` 统一检查。通知、选择器和其他带外阴影的面板共用 [fade_slide](../crates/ui/src/animation/mod.rs)，面板完全不透明后再显示外阴影。

`Select` 和 `DatePicker` 共用 [combo_box](../crates/base/src/overlay/combo_box.rs) 触发器。刷新选项时，[SelectState](../crates/base/src/select/model.rs) 保留原位置上值相同的选项，只查找位置变化的选项和之前保留的缺失项。大量文本值需要查找时，复用旧筛选结果的空间，按值排序行号并二分查找。少量查找和其他自定义值仍用相等比较。选中项按新菜单顺序排列，仍缺失的项按原顺序处理。

搜索词为空且旧行号完整时，选项重排不改变行号序列，增删选项只需补齐或截短尾部。旧行号只覆盖部分选项或已用于按值排序时，重新生成菜单行号。有搜索词时按新标签重新筛选。每次刷新都会使旧的点击事件失效。

表格仅在注册行操作后创建 `RowNavigation`。刷新时先比较原位置的行键，位置发生变化才查找整张表。视图在表格聚焦后处理待滚动的行。

## 动画

固定时序、串联、循环和弹簧使用 GPUI 的内置动画。目标可能在中途变化且需要指定时长时，使用 `Transition`。接口选择和调用示例见[动画与过渡](api-design.md#动画与过渡)。

| 要改什么 | 代码位置 | 职责 |
| --- | --- | --- |
| 目标变化时如何过渡 | Base 的 [motion/transition.rs](../crates/base/src/motion/transition.rs) | 使用 GPUI 时钟、元素状态、`Interpolate` 和 `AnimationPhase`。每段保留起始值、目标、时长和曲线，反向时从当前值继续。只依赖 GPUI 和标准库。 |
| 自行采样的效果何时重绘 | Base 的 [motion/frame.rs](../crates/base/src/motion/frame.rs) | 同一窗口的过渡、回弹、骨架屏和错峰入场合用一次 `on_next_frame`，每个活动视图只收到一次通知。GPUI 自带动画沿用其内部调度。 |
| 动效的默认值与覆盖 | Theme 的 [motion/mod.rs](../crates/theme/src/motion/mod.rs) 和 [motion/easing.rs](../crates/theme/src/motion/easing.rs) | 定义时长、曲线、弹簧和错峰位移。主题加载时检查参数。 |
| 多个控件共用的视觉效果 | UI 的 [animation/mod.rs](../crates/ui/src/animation/mod.rs)、[toggle.rs](../crates/ui/src/animation/toggle.rs) 和 [entrance.rs](../crates/ui/src/animation/entrance.rs) | 将过渡组合成切换进度、按绘制顺序淡入上移等效果。`animated` 在减少动效时显示终帧。 |
| 动画改变哪些属性 | [Switch](../crates/ui/src/switch/mod.rs)、[Checkbox](../crates/ui/src/checkbox/mod.rs) 等组件 | Switch 用进度定位滑块，Checkbox 用进度控制勾选标记的透明度。各组件管理挂载、卸载、焦点与回调。 |

## 添加一个组件

1. 先找可复用的 Base 行为和 [UI 样式](../crates/ui/src/style/)。在 `crates/ui/src/<name>/mod.rs` 实现视图，从 [lib.rs](../crates/ui/src/lib.rs) 导出公开接口。
2. 组件文案放在 [ui/locales/](../crates/ui/locales/)。示例文案、页面标题和搜索名称放在 [gallery/locales/](../examples/gallery/locales/)。
3. 在 [pages/](../examples/gallery/src/pages/) 下建立同名页面，在 [pages/mod.rs](../examples/gallery/src/pages/mod.rs) 声明模块。参照 [Button](../examples/gallery/src/pages/button.rs) 定义 `USAGE` 和 `VARIANTS`，其中 `VARIANTS[0]` 也用于总览预览。
4. 在 [catalog.rs](../examples/gallery/src/catalog.rs) 按英文标题登记页面，更新数量测试。简单示例使用 `example!`，需要分别生成预览和代码时使用 `variant`。
5. 如需完整程序，参照 [Table](../examples/gallery/src/pages/table/mod.rs) 将同一份 `example.rs` 用于预览、复制和独立运行，并在 [Gallery 清单](../examples/gallery/Cargo.toml) 注册 `[[example]]`。
6. 补充行为测试和 [Gallery 交互测试](../examples/gallery/src/shell/tests/)，在仓库根目录运行 [README 中的检查](../README.md#verification)。用 `cargo run -p treen-gallery -- Button` 查看效果，将 `Button` 换成对应页面的英文标题。

## 逐个验收组件

每次选一个组件，从一个真实用法走完创建、显示、交互、更新和移除。先判断行为和职责，再决定是否值得优化。

| 验收项 | 需要回答的问题 | Button 的检查方法 |
| --- | --- | --- |
| 用法和行为 | 调用方必须提供什么？哪些状态由组件自己管理？ | 对照 Gallery 的普通按钮和复制按钮。检查指针、键盘、禁用、焦点环、读屏名称及复制反馈。 |
| 职责和生命周期 | 哪一层创建状态？谁触发更新？移除后谁释放资源？ | GPUI 负责布局和事件分发，Base 的 `Pressable` 处理激活和焦点，UI 绘制按钮。复制确认由对应按钮持有，移除时取消计时。 |
| 成本归属 | 哪些工作只在首次使用发生？哪些随按钮数量或更新次数增长？ | 分别测空页面、可点击的 GPUI 元素、`Pressable` 和完整按钮。用一组按钮复测，记录只更新其中一个时相邻按钮的构建次数。 |
| 取舍 | 哪项开销影响了用户？改动后还有哪些代价？ | 分开看首次使用、连续交互、复位和卸载。复核外观、键盘和无障碍行为。收益小且实现更复杂时，保留简单写法。 |

对照 Kit 和 Zed 时，先在相同 GPUI 父视图中测组件，再按各自的接入方式测完整路径。记录初始化、窗口根视图、首次字体解析和组件挂载各自的计时范围。两组数据都保留，避免把提前完成的工作算成节省。只有多个组件确实共享相同行为和释放时机，才考虑提取共享实现。

## 测试与基准

单元测试通过 `#[cfg(test)]` 加载。局部规则直接写在实现文件的 `mod tests { … }` 里。多组场景放在所属模块的 `tests.rs`。拆分测试文件时，将入口移到 `tests/mod.rs`，把共用视图放在入口，按行为组织同级文件。见[滚动测试](../crates/base/src/scroll/tests/mod.rs)和[菜单测试](../crates/ui/src/menu/tests/mod.rs)。跨包复用的无头测试操作放在 [test_support.rs](../crates/base/src/test_support.rs)。

| 目的 | 位置 |
| --- | --- |
| 验证单个组件 | [Breadcrumb 末尾的导航测试](../crates/ui/src/breadcrumb/mod.rs) 和 [Button 的独立测试模块](../crates/ui/src/button/tests.rs) |
| 复用测试环境和输入操作 | [ui/src/lib.rs](../crates/ui/src/lib.rs) 末尾的测试辅助函数 |
| 通过公开接口验证多个组件的交互 | [ui/tests/activation.rs](../crates/ui/tests/activation.rs) |
| 检查应用只依赖 `treen` 时的用法 | [gallery/tests/](../examples/gallery/tests/) |

在仓库根目录运行 `cargo test -p treen-ui` 检查组件库，或用 `cargo test -p treen-ui --lib button::tests` 和 `cargo test -p treen-ui --test activation` 分别检查按钮及跨组件点击行为。

[基准项目](../benchmarks/README.md)使用独立的 Cargo 工作区与锁文件。主工作区的构建和测试不会编译 Kit 或 Zed。运行 `cargo bench-ui` 测量绘制与交互耗时，或用 `cargo bench-ui --bench sidebar` 单独测量侧边栏。详见[无头基准](../benchmarks/README.md#headless-benchmarks)和[窗口基准](../benchmarks/README.md#window-benchmarks)。
