# 简颉桌面助手 · 真实多窗口与 Rust 调度计划

总任务点：189（前置 1 · A Rust 领域层 34 · B Rust 应用层 42 · C 前端契约与 Mock 基座 24 · D Mock 适配 22 · E 视图与外壳 38 · F 验证工具 22 · G 收口 6）

## 1. 功能概述

### 1.1 目标

把现在的「单窗口模拟桌面」改成真实多窗口。设置中心、计划看板、今日任务、弹窗提醒、预提醒、健康锁屏各自是一个独立的 Tauri 窗口。每个窗口由明确的事件触发打开。入口是系统托盘的右键菜单和全局快捷键。提醒调度、暂停、提醒页与锁屏的开关规则用 Rust 重写。其余规则仍留在 `src/mock/`。

### 1.2 范围

包含：

- 七个真实窗口：`today`、`settings`、`board`、`prelock`、`popup`、`lock`、`toast`。
- 系统托盘：图标带四态圆点，左键打开设置中心，右键弹菜单。菜单含页面预览子菜单。
- 四组全局快捷键：立即开始锁屏、暂停全部提醒、打开计划看板、打开今日任务。组合键取自已生效设置。
- 启动时与系统从睡眠恢复时，打开今日任务窗口。
- Rust 调度：到点判定、三种暂停来源、错过处理、稍后重弹、取消锁屏后重排、保存后重算。
- Rust 会话状态机：预提醒卡、弹窗卡、整屏预览页、正式与预览锁屏、休息计时、完成层。
- 跨窗口共享数据的唯一存放处放在 Rust。六个共享域带版本号。版本不符时以 Rust 为准重放一次。
- 提示条独立窗口。提示条队列与驻留计时放在 Rust。
- 验证三层：Rust 规则单测、浏览器联调台上的既有用例与截图回归、真机窗口用例。
- 删除单窗口外壳：自绘任务栏、页面内托盘菜单、页面预览菜单、退出卡片、页面内热键。
- 删除设置项「启动后仅在托盘运行」。

不包含：

- 把 02、03、04、05、09、10 的规则搬进 Rust。它们仍在 `src/mock/`。
- 数据落盘。共享数据只在 Rust 内存里，重启回到基准数据。
- 系统锁屏模式。设置里不新增选项。
- 单实例保护、打包与安装程序。
- 修改 `docs/模块需求/` 与 `docs/测试用例/`。需求文档是定稿。本计划与文档的冲突清单见 5.2。

### 1.3 用户已确认的决定（2026-11-25）

| 事项 | 决定 |
|---|---|
| 调度与共享状态 | 放进 Rust。提醒调度、暂停、提醒页与锁屏的开关规则用 Rust 重写并带单元测试。其余规则留在 Mock。不设后台常驻网页。 |
| 自绘任务栏 | 去掉。入口只有系统托盘右键菜单和全局快捷键。暂停状态文字进托盘菜单项，圆点状态画进托盘图标。 |
| 主窗口并存 | 设置中心、计划看板、今日任务各自独立，可以同时打开。 |
| 标题栏 | 用原型样式的自绘标题栏。窗口不显示系统边框。按住标题栏拖动。 |
| 页面预览入口 | 放进托盘菜单的「页面预览」子菜单。三项分别是弹窗页面、预提醒页面、锁屏页面。 |
| 启动行为 | 启动与唤醒都无条件打开今日任务。删除设置项「启动后仅在托盘运行」。 |
| 锁屏窗口 | 最大化，并置于所有窗口最前方。系统任务栏保持可见。 |

### 1.4 技术约束

- 运行环境：bun 1.4.4；Vue 3.5、Element Plus 2.14.8、Pinia 4.1.0；Tauri 2.12.5、wry 0.57.2、tao 0.37.2；Rust 1.99.1；工具链 `x86_64-pc-windows-gnu`。
- 架构红线见 `AGENTS.md` 第 21–28 行，全部适用。`domain/` 不依赖 tauri。规则函数返回事件列表，由应用层执行副作用。
- Rust 编码规范见 `AGENTS.md` 第 4.1、4.2 节：禁止 `unwrap()`/`expect()` 出现在非测试代码；单函数不超过 80 行；command 函数不超过 15 行；数字上限写成常量。
- 编码工作流见 `rule://coding-conventions`：注释用中文写业务意图，标识符只用 ASCII，异常具体捕获。
- 本机 cargo 源是本地镜像 `127.0.0.1-96d14c43885c939b`。`tauri-plugin-autostart` 2.7.0 与其依赖 `auto-launch` 尚未缓存，需要联网拉取。其余依赖均已在缓存。
- 工作区现状：上一轮的 139 个新增文件已在暂存区，尚未提交。本计划不执行任何 git 写命令。

## 2. 调研来源

| 来源 | 关键发现 |
|---|---|
| `src-tauri/tauri.conf.json:13-24`、`capabilities/default.json:5-11` | 现在只有一个窗口 `main`。权限只授予 `main`。 |
| `src-tauri/src/app/mod.rs:17-27` | 唯一装配点。只注册了 opener 插件与 5 个 `ping_*` 探针命令。 |
| `src-tauri/src/domain/*.rs` | 只有占位类型，字段形状与前端 JSON 不一致。没有任何 `#[cfg(test)]`。测试只有 `tests/domain_test.rs` 的 3 条。 |
| `src-tauri/Cargo.toml:23` | `tauri` 的 `features = []`，托盘接口没有编译进来。需要加 `tray-icon`。 |
| tauri 2.12.5 源码 | `RunEvent::Resumed` 存在（`app.rs:252`，桌面可用）。`WebviewWindowBuilder` 与 `WebviewWindow` 的窗口接口全部核实到行。`Monitor::work_area()` 存在（`window/mod.rs:96`）。`Image::new_owned` 存在（`image/mod.rs:193`）。 |
| tauri 2.12.5 `manager/webview.rs:476-485` | 窗口 `url` 写成 `index.html?win=settings` 时，基础地址会与这段路径拼接。查询参数可以保留。 |
| tauri-utils 2.10.2 `config.rs:1952` 起 | `WindowConfig` 可用字段已核实：`label`、`url`、`center`、`width`、`height`、`minWidth`、`minHeight`、`resizable`、`minimizable`、`title`、`focus`、`transparent`、`visible`、`decorations`、`alwaysOnTop`、`skipTaskbar`、`additionalBrowserArgs`、`shadow`。 |
| `gen/schemas/desktop-schema.json` | `core:window:allow-start-dragging`（1874 行）与 `core:webview:allow-internal-toggle-devtools`（1244 行）存在。 |
| cargo 缓存 | 已有 `tauri-plugin-global-shortcut` 2.4.1、`tauri-plugin-dialog` 2.8.4、`chrono` 0.4.45、`tokio` 1.53/1.54、`rand` 0.9/0.10、`tray-icon` 0.25.1、`muda` 0.20.0。 |
| global-hotkey 0.8.0 `hotkey.rs:198-218` | 组合键字符串按 `+` 切分，大小写不敏感。修饰键认 `CTRL`、`ALT`、`SHIFT`、`SUPER`。主键必须在最后。 |
| `tauri-plugin-global-shortcut-2.4.1/src/lib.rs` | `Builder::new().with_handler(...).build()`（462、475 行）；`on_shortcut`（183 行）、`unregister_all`（260 行）、`is_registered`（272 行）。 |
| `tauri-plugin-dialog-2.8.4/src/lib.rs`、`models.rs` | `app.dialog().message(..).title(..).kind(..).buttons(MessageDialogButtons::OkCancelCustom(..)).show(\|ok\| ..)`（188、298、321、330、338 行）。 |
| https://v2.tauri.app/plugin/autostart/ | `tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None)`；`app.autolaunch().enable()/disable()/is_enabled()`。要求 Rust 1.90 以上。 |
| `src/App.vue:22-40`、`src/layouts/DockBar.vue` | 单窗口外壳的装配点。三个主窗口用 `v-show` 叠在舞台上。 |
| `src/api/commands.ts:19-39`、`src/api/events.ts:38-62` | 命令传输与事件源都可以注入。这是改路由的落点。 |
| `src/mock/scheduler.ts:146-908` | 调度规则的 TypeScript 实现。Rust 版逐函数移植，对应关系见 3.5。 |
| `src/mock/handlers/player.ts:112-365,532-542` | 08 的 24 条命令。其中会话类命令进 Rust，窗口内交互命令留在 Mock，分界见 3.3。 |
| `src/mock/handlers/pages.ts`、`src/mock/ops/page-views.ts` | 07 的整屏页、角落卡、视频弹窗。倒计时现在由前端定时器驱动（`PrelockPage.vue:67-81`），要改成读 Rust 会话视图。 |
| `src/mock/ops/toast-queue.ts`、`src/mock/context.ts:62-83` | 提示条的入队、驻留计时与移除都在 TypeScript。 |
| `src/mock/seed.ts:97-128` | `MockState` 的全部字段。共享域与窗口私有域的分界见 3.4。 |
| `docs/模块需求/01-*.md:251`、`09-*.md:307`、`10-*.md:28` | 三处规定「同一时间只显示一个主窗口」。本次按用户决定改成各自独立。 |
| `docs/模块需求/06-*.md:223-238,251-263` | 调度的 16 条规则与 5.4 的期望。 |
| `docs/模块需求/07-*.md:62-68,261-276` | 弹窗位置五个取值；页面五条关闭路径；角落卡同一时间只显示一张。 |
| `docs/模块需求/08-*.md:189-191,336-362` | 八种进入方式；正式与预览的差别；五种退出方式；完成层 15 秒。 |
| `tools/ui-check/lib.ts:27-36,465-480` | 就绪判据是 `#dock`。`startPage` 的默认地址不带窗口参数。 |
| `tools/ui-check/cases/*.ts`、`docs/模块需求/_tools/shots/*.ts` | 96 条用例里 75 条依赖任务栏选择器或调试接口。107 张配方里 57 张显式引用 `#dock`。01 组 11 张与 06 的 `paused-dock` 以任务栏本身入镜。 |
| `src/styles/dock.css:151-160` | 自绘任务栏高 56 像素。整屏参考图的底部 56 像素是任务栏。 |
| `local://jianjie-frontend-mock-phase-plan.md` 3.7.1、3.7.2 | 上一轮已批准的取舍。本次沿用：错过超过 60 秒的提醒跳过不补；取消锁屏后从当下重算；稍后到点遇暂停则丢弃；页面预览里的预提醒页归零后进入正式锁屏；热键四组都生效。 |

## 3. 方案

### 3.1 窗口清单

七个窗口全部在 `src-tauri/tauri.conf.json` 的 `app.windows` 里静态声明。启动时一次建好，用时只做显示与隐藏。这样到点即现，不需要现建网页。URL 统一写 `index.html?win=<label>`。

| 顺序 | label | 标题 | 初始尺寸 | 最小尺寸 | 显示 | 其它配置 |
|---|---|---|---|---|---|---|
| 1 | `today` | 简颉 · 今日任务 | 760×764 | 520×520 | `visible: true`、`focus: true` | `center: true`、`decorations: false`、`resizable: true` |
| 2 | `settings` | 简颉 · 设置中心 | 1088×764 | 880×600 | `visible: false`、`focus: false` | 同上 |
| 3 | `board` | 简颉 · 计划任务看板 | 1180×764 | 960×600 | `visible: false`、`focus: false` | 同上 |
| 4 | `prelock` | 简颉 · 锁屏预提醒 | 372×420 | 不设 | `visible: false`、`focus: false` | 透明窗口，见下 |
| 5 | `popup` | 简颉 · 弹窗提醒 | 372×420 | 不设 | `visible: false`、`focus: false` | 透明窗口，见下 |
| 6 | `lock` | 简颉 · 健康锁屏 | 1180×764 | 不设 | `visible: false`、`focus: false` | `decorations: false`、`alwaysOnTop: true`、`skipTaskbar: true`、`resizable: false`、`minimizable: false`、`additionalBrowserArgs: "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required"` |
| 7 | `toast` | 简颉 · 提示 | 372×120 | 不设 | `visible: false`、`focus: false` | 透明窗口，见下 |

透明窗口指：`decorations: false`、`transparent: true`、`shadow: false`、`alwaysOnTop: true`、`skipTaskbar: true`、`resizable: false`。

尺寸依据：`src/styles/dock.css:17-35` 与 `windows.css` 里 `.win` 是 `min(1180px,100%) × min(764px,100%)`，`#win-settings` 宽 1088，`#win-tasks` 宽 760。窗口内容区刚好等于这些值，页面里的宽度规则不用改。

旧窗口 `main` 从配置里删除。

### 3.2 触发规则

| 触发 | 行为 | 依据 |
|---|---|---|
| 应用启动（含开机自启） | `today` 已按配置显示，再执行一次 `show_main("today")` 确保聚焦 | 用户指示 |
| 系统从睡眠恢复 | 先立即跑一次调度判定，再 `show_main("today")` | 用户指示；06:256 |
| 托盘左键单击 | `show_main("settings")` | 01:235 |
| 托盘右键 | 系统弹出菜单 | R01-04 |
| 菜单：打开设置中心、打开计划任务看板、打开今日任务 | `show_main(<label>)` | 01:57-59 |
| 菜单：开始健康锁屏 | 打开正式锁屏。内容取「启用的锁屏型提醒」里 id 最小的一条；没有则取第一条提醒；一条都没有则用默认内容 | 01:60 |
| 菜单：暂停所有提醒 | 未暂停时手动暂停。已暂停时手动恢复。菜单项文字见 3.8 | 01:61、R06-07 |
| 菜单：页面预览 ▸ 弹窗页面 | 打开 `popup` 的整屏页形态，预览 | R01-14 |
| 菜单：页面预览 ▸ 预提醒页面 | 打开 `prelock` 的整屏页形态，预览 | R01-14 |
| 菜单：页面预览 ▸ 锁屏页面 | 打开 `lock`，60 秒预览 | R01-14 |
| 菜单：退出程序 | 原生确认框。点「退出」后 `app.exit(0)` | 01:62 |
| 快捷键：立即开始锁屏 | 锁屏外进入正式锁屏。锁屏内且退出方式为「按热键」时退出锁屏 | 01:290 |
| 快捷键：暂停全部提醒 | 切换手动暂停与恢复 | 06:258 |
| 快捷键：打开计划看板、打开今日任务 | `show_main(<label>)` | R01-15 |
| 锁屏打开时 | 只有「立即开始锁屏」在退出方式为「按热键」时响应 | R01-16 |
| 整屏预览页打开时 | 四组快捷键都不响应 | R01-16 |
| 弹窗型提醒到点 | 打开 `popup` 角落卡，停留 `popupHold` 秒。0 表示不自动收起 | R06-06 |
| 锁屏型提醒到点，提前时间大于 0 | 打开 `prelock` 角落卡，倒计时 `advance` 秒 | R06-04 |
| 预提醒倒计时归零，或点「现在锁屏」 | 关 `prelock`。`lock` 最大化、置顶、聚焦 | R06-04、用户指示 |
| 锁屏型提醒到点，提前时间等于 0 | 直接打开 `lock` | R06-05 |
| 锁屏休息计时结束 | 进入完成层。正式休息 15 秒后自动关闭并提示「休息结束」 | R08-24、R08-27 |
| 主窗口收到关闭请求 | 阻止关闭，改为隐藏，并提示「已最小化到托盘」 | R01-08 |
| `lock` 收到关闭请求 | 阻止关闭，不做别的 | R08-20 |

「关闭请求」包含三条路：点自绘标题栏的最小化按钮、点关闭按钮、系统级关闭（Alt+F4、任务栏右键关闭）。三条路效果相同。

托盘菜单结构（顺序固定）：

```text
打开设置中心            id = settings
打开计划任务看板        id = board
打开今日任务            id = today
开始健康锁屏            id = lock
── 分隔线 ──
暂停所有提醒 · 运行中   id = pause   （文字动态，见 3.8）
页面预览                id = preview （子菜单）
    弹窗页面            id = preview-popup
    预提醒页面          id = preview-prelock
    锁屏页面            id = preview-lock
── 分隔线 ──
退出程序                id = quit
```

### 3.3 Rust 与 Mock 的职责边界

| 职责 | 归属 | 说明 |
|---|---|---|
| 到点判定、下次触发、错过处理、间隔改动重排 | Rust | `domain/scheduler.rs` |
| 三种暂停来源与恢复 | Rust | 同上 |
| 预提醒卡、弹窗卡、整屏预览页的开与关 | Rust | `domain/session.rs` |
| 锁屏的休息计时、暂停继续、完成层、自动关闭 | Rust | 同上 |
| 到点时挑哪段视频、哪张背景 | Rust | `domain/pick.rs` |
| 状态文字、退出提示、节奏文案、时间格式化 | Rust | `domain/text.rs` |
| 六个共享域的存放与版本号 | Rust | `app/store.rs` |
| 提示条队列与驻留计时 | Rust | `app/state.rs` 里的队列 |
| 窗口、托盘、快捷键、开机自启、唤醒、退出 | Rust | `app/windows.rs`、`tray.rs`、`hotkeys.rs`、`mod.rs` |
| 设置的草稿、保存、应用、取消与校验 | Mock | `src/mock/handlers/settings.ts` |
| 提醒、内容库、模板的增删改 | Mock | 对应 handler |
| 看板与今日任务的任务树规则、Markdown 方言 | Mock | `src/mock/ops/` |
| 锁屏窗口内的交互：视频轮播、进度、音量、白噪音、任务面板开合 | Mock | `handlers/player.ts` |
| 视频弹窗（从角落卡缩略条打开） | Mock | `handlers/pages.ts` |

08 的 24 条命令按下面的表分流。表外的命令保持现状。

| 命令 | 去向 |
|---|---|
| `player-start`、`lock-preview` | 由 `session_open_preview` 取代，进 Rust |
| `player-exit`、`player-complete`、`player-toggle`、`player-seek` | 进 Rust，对应 3.4 的 `session_lock_*` |
| `p-full` | 进 Rust，对应 `session_stage_fullscreen` |
| `p-task-toggle`、`p-task-add`、`p-task-del` | 留 Mock。改的是共享域 `today`，自动提交 |
| `p-tasks-toggle`、`carousel-go`、`p-toggle`、`p-seek`、`video-list`、`video-picker-*`、`player-mute`、`player-volume`、`player-sound`、`player.get` | 留 Mock，只改窗口本地状态 |

提示音留在前端。锁屏窗口看到会话进入锁屏时，若 `cueStart` 为真就播放开始音。看到进入完成层时，若 `cueEnd` 为真就播放结束音。看到会话在未完成时结束，若 `cueEnd` 为真也播放结束音。

### 3.4 数据契约

前端类型定义在 `src/api/types.ts`，Rust 结构定义在 `src-tauri/src/domain/model.rs`。两边字段名逐个对应。Rust 结构一律加 `#[serde(rename_all = "camelCase")]`。

**共享数据 `SharedData`**。六个共享域，由设置中心、看板、今日任务、锁屏四个窗口写入：

```text
configSaved      AppConfig       上次保存的设置
configApplied    AppConfig       已生效的设置
remindersSaved   Reminder[]      上次保存的提醒
library          { items: LibraryItem[], defaultVideoId: string | null }
templates        原样透传        不解释结构
board            原样透传        只含 lanes、lines、laneWidth 三个字段
today            原样透传        只含 items 一个字段
```

`AppConfig` 等于现在的 `AppConfig` 去掉 `startTrayOnly`。`Reminder` 与 `LibraryItem` 的字段与现在完全一致。可选字段 `gapUnit`、`advanceUnit` 在 Rust 里是 `Option<DurationUnit>`，并加 `#[serde(default)]`。

快照 `Snapshot` 的形状是 `{ revision: number, initialized: boolean, data: SharedData | null }`。`revision` 从 1 开始，每提交一次加 1。从未初始化时 `revision` 为 0。

**调度视图 `SchedulerView`**：`{ paused, pauseReason, pauseStatusText, menuPauseText, nextFireAt }`。字段含义同现在的 `ShellView` 同名字段。

**会话视图 `SessionView`**：

```text
kind       'none' | 'prelock' | 'popup' | 'lock'
form       'corner' | 'fullscreen'     卡片类会话才有意义
preview    boolean
card       ReminderCardView | null     kind 为 prelock 或 popup 时有值
lock       LockSessionView | null      kind 为 lock 时有值
paused     boolean                      提醒是否暂停中
```

`ReminderCardView` 是现在 `CornerCardView` 的全部字段（去掉 `open`），再加四个字段：`preBody`、`positionLabel`、`holdSec`、`titleCount`。前端原来的 `CornerCardView` 与 `PageCardView` 两个类型都改成从它取字段子集。

`LockSessionView` 是现在 `PlayerView` 里由 Rust 决定的字段：`preview`、`mode`、`kicker`、`when`、`title`、`body`、`img`、`bg`、`alt`、`mediaTitle`、`durationSec`、`elapsedSec`、`playing`、`complete`、`completeTitle`、`completeText`、`autoCloseLeft`、`exitHint`、`exitButtonText`、`videos`、`videoDuration`、`videoHasFile`、`stageFullscreen`。再加五个从已生效设置带出的字段：`exitMethod`、`cueStart`、`cueEnd`、`volume`、`cueVolume`。带出的原因是锁屏窗口只能读到基准的草稿，读不到设置中心窗口里正在编辑的草稿。前端的 `PlayerView` 改成 `LockSessionView` 与窗口本地字段的合并。本地字段是：`open`、`muted`、`volume`、`whiteNoise`、`tasksOpen`、`videoIndex`、`videoPlaying`、`videoElapsed`。本地 `volume` 的初值取会话视图带出的 `volume`。

**原生命令**。命令参数用小驼峰。没有视图可返回的命令返回 `null`，前端的 store 据此不替换视图。

| 命令 | 入参 | 返回 | 说明 |
|---|---|---|---|
| `data_pull` | 无 | `Snapshot` | 拉最新快照 |
| `data_init` | `data: SharedData` | `Snapshot` | 未初始化时写入。已初始化则返回现有快照 |
| `data_commit` | `baseRevision: number`、`data: SharedData` | `Snapshot` | 版本不符时失败，错误码 `stale`，并带 `stale: Snapshot` |
| `scheduler_get` | 无 | `SchedulerView` | |
| `scheduler_pause` | 无 | `SchedulerView` | 手动暂停 |
| `scheduler_resume` | 无 | `SchedulerView` | 手动恢复。在暂停时段内恢复时，本时段不再自动暂停 |
| `session_get` | 无 | `SessionView` | |
| `session_open_preview` | `request: PreviewRequest` | `SessionView` | 见下 |
| `session_dismiss` | 无 | `SessionView` | 关闭当前卡片。知道了、叉、点空白、Esc、返回设置都走它 |
| `session_snooze` | `minutes: number` | `SessionView` | |
| `session_cancel_lock` | 无 | `SessionView` | |
| `session_lock_now` | 无 | `SessionView` | |
| `session_lock_toggle` | 无 | `SessionView` | 暂停或继续休息计时 |
| `session_lock_seek` | `seconds: number` | `SessionView` | 拖到最右即结束 |
| `session_lock_complete` | 无 | `SessionView` | 点「休息完成」 |
| `session_lock_exit` | 无 | `SessionView` | 退出锁屏 |
| `session_stage_fullscreen` | `on: boolean` | `SessionView` | 不是视频画面时失败，错误码 `not-video`，消息「当前不是视频画面」 |
| `session_card_fit` | `width`、`height` | `null` | 前端量好卡片尺寸后上报，Rust 据此定窗口大小与位置 |
| `window_open` | `target: string` | `null` | 取值 `settings`、`board`、`today` |
| `window_close` | 无（Rust 自动取调用窗口） | `null` | 隐藏调用它的窗口 |
| `window_toggle_maximize` | 无（自动取调用窗口） | `null` | |
| `window_get_state` | `label: string` | `WindowState` | `{ visible, focused, maximized, position: [x, y], size: [w, h] }`。供真机用例使用 |
| `toast_push` | `cfg: ToastConfig` | `null` | |
| `toast_dismiss` | `id: string` | `null` | |
| `toast_list` | 无 | `ToastItem[]` | |
| `toast_fit` | `width`、`height` | `null` | |
| `tray_get_state` | 无 | `{ dotState, pauseText, trayStyle }` | 供真机用例使用 |
| `app_quit` | 无 | `null` | 直接退出，不弹确认。供真机用例收尾使用 |
| `debug_tray_item` | `item: string` | `null` | 与点击托盘菜单项走同一个处理函数 |
| `debug_hotkey` | `key: string` | `null` | `key` 取 `lock`、`pause`、`board`、`task`。走同一个处理函数 |
| `debug_resume` | 无 | `null` | 走与系统唤醒同一个处理函数 |

`PreviewRequest` 的形状是 `{ kind: 'prelock' | 'popup' | 'lock', form?: 'corner' | 'fullscreen', reminder?: Reminder, reminderId?: string, itemId?: string }`。取值规则：

- 给了 `itemId`：进入预览锁屏，内容取该内容库条目，来源记为内容库试播。
- `kind` 为 `lock`：进入预览锁屏。内容按 `reminder`、`reminderId`、第一条锁屏型提醒的顺序取。
- `kind` 为 `prelock` 或 `popup`：打开整屏预览页。`form` 省略时取 `fullscreen`。内容按 `reminder`、`reminderId`、该类型第一条提醒的顺序取。
- 已有锁屏在进行时，锁屏类预览失败，错误码 `session-busy`，消息「健康锁屏已在进行」。卡片类预览顶掉已有的卡片。

**事件**。五个事件都广播到全部窗口。载荷里带来源窗口 `source`，窗口据此忽略自己提交的广播。

| 事件 | 载荷 | 何时发 |
|---|---|---|
| `data://changed` | `Snapshot` 加 `source: string` | 提交成功或初始化后 |
| `scheduler://changed` | `SchedulerView` | 暂停状态、状态文字或下次触发表变化时 |
| `session://changed` | `SessionView` | 会话有任何变化时。锁屏进行中每秒发一次 |
| `toast://changed` | `ToastItem[]` | 提示条入队或移除时 |
| `window://maximized` | `boolean` | 看板窗口最大化状态变化时 |

**错误**。Rust 命令的失败统一用 `CommandError { ok: false, code, message, stale? }`。前端的原生传输把被拒绝的调用转成这个对象返回。这样现有的 `decodeCommandResult()` 不用改。

**共享数据的前端同步流程**：

1. 窗口启动时 `data_pull`。`initialized` 为假时调 `data_init` 交上本地的基准数据，否则用返回的数据覆盖本地镜像。
2. 每条 Mock 命令执行前后，比较六个共享域的 JSON 串。有变化就 `data_commit`，带上本地 `revision`。
3. 返回 `stale` 时，用 `stale` 里的快照覆盖本地镜像，重新执行这条命令一次，再提交。第二次仍是 `stale` 则返回失败对象，消息「数据已被其它窗口修改，请重试」。
4. 收到 `data://changed` 且 `source` 不是自己时，覆盖本地镜像，并对六个域各发一次本域的视图事件。

命令执行期间产生的提示条先暂存，提交成功后再发送。这样重放命令不会重复弹提示条。

窗口私有状态不进共享数据。包括：`configDraft`、`reminders`（编辑中的提醒）、当前页签、热键录入项、看板的 `maxed`、今日任务的 `markdownMode`、各弹窗的开关。另外两个本地字段也不进：`state.schedulerView` 是调度视图的本地缓存，由 `scheduler://changed` 事件写入；`state.videoModal` 是视频弹窗的状态，原来挂在 `state.page.video` 下。

### 3.5 调度规则（`domain/scheduler.rs`）

逐函数移植 `src/mock/scheduler.ts`。时间由调用方传入，结构体里不读系统时钟。

| TypeScript | Rust | 规则要点 |
|---|---|---|
| `advanceLeadMs`（484–497 行） | `advance_lead_ms` | 锁屏型且提前时间大于 0 时返回提前秒数乘 1000，否则 0 |
| `nextFixedAt`（418–445 行） | `next_fixed_at` | 取今天未来最近的时间点。没有则取明天最早一组。时间点全非法时返回现在加一天 |
| `nextWindowStart`（447–459 行） | `next_window_start` | 把时刻对齐到提醒时段的下一段起点 |
| `nextIntervalAt`（461–481 行） | `next_interval_at` | 上次触发加间隔。已过去的间隔不补，改为现在加间隔。落在时段外时顺延到时段起点 |
| `computeNext`（499–512 行） | `compute_next` | 规则时间减提前量 |
| `ensureNextFires`（523–542 行） | `reschedule_all` | 重算全部启用的提醒。停用的从表里移除 |
| `syncGapChange`（812–839 行） | `sync_gap_change` | 间隔改短时下次触发立刻到期。改长时从当下重算 |
| `checkPauseWindow`（224–253 行） | `check_pause_window` | 每 20 秒检查一次。进入时段自动暂停，离开自动恢复。时段内手动恢复过则本时段不再暂停 |
| `pauseAll`、`resumeAll`（159–193 行） | `pause`、`resume` | 只记录第一个原因。指定来源恢复时只在来源匹配时解除 |
| `fire`（841–857 行） | `fire_plan` | 返回三种之一：预提醒、直接锁屏、弹窗卡 |
| `tick`（865–908 行） | `tick` | 顺序：时段检查、卡片倒计时、逐条判定到点 |

常量：错过阈值 60 秒（`MISS_SKIP_MS`）；一天 86_400_000 毫秒；时段检查间隔 20 秒。

`tick` 返回事件列表，不执行副作用。事件有五种：`Fire(提醒 id, 类型)`、`Missed(提醒 id)`、`WindowPauseStarted`、`WindowPauseEnded`、`Rescheduled`。应用层拿到事件后开窗、弹提示条、刷新托盘。

阻塞条件：暂停中、锁屏进行中、整屏预览页打开时，到点不触发。角落卡开着时，其它到点提醒等待，不改它们的下次触发时间。

暂停文字共五种，规则同 `pauseStatusText()`（256–276 行）。托盘圆点四态的优先级同 `dotState()`（306–322 行）：护眼播放、暂停、提醒中、常态。

### 3.6 会话状态机（`domain/session.rs`）

状态有四种：没有会话、预提醒、弹窗卡、锁屏。

| 当前状态 | 事件 | 下一状态 | 副作用事件 |
|---|---|---|---|
| 没有 | 调度到点，锁屏型，提前时间大于 0 | 预提醒（角落卡） | `OpenWindow("prelock")` |
| 没有 | 调度到点，锁屏型，提前时间为 0 | 锁屏（正式） | `OpenLock` |
| 没有 | 调度到点，弹窗型 | 弹窗卡（角落卡） | `OpenWindow("popup")` |
| 没有 | 预览请求 | 对应的预览会话 | `OpenWindow` 或 `OpenLock` |
| 预提醒 | 倒计时归零 | 锁屏（正式） | `CloseWindow("prelock")`、`OpenLock`、提示「预提醒结束」「倒计时归零，已进入健康锁屏。」 |
| 预提醒 | 现在锁屏 | 锁屏（正式） | 同上，不带提示条 |
| 预提醒 | 取消锁屏 | 没有 | `CloseWindow`、重排这条提醒、提示「本次锁屏已取消」「提醒会按原规则重新计时。」 |
| 预提醒或弹窗卡 | 稍后 N 分钟 | 没有 | `CloseWindow`、下次触发设为现在加 N 分钟、提示「已稍后 N 分钟」「到时会再次打开预提醒页面。」 |
| 预提醒或弹窗卡 | 关闭 | 没有 | `CloseWindow`、提示「提示已关闭」「锁屏计划仍按原规则执行。」 |
| 弹窗卡 | 停留时间归零 | 没有 | `CloseWindow`、提示「弹窗提醒已收起」「按弹出时长自动收起，提醒会按原计划继续。」 |
| 锁屏 | 计时到点，或拖到最右，或点「休息完成」 | 锁屏的完成层 | 无 |
| 锁屏的完成层 | 正式休息满 15 秒 | 没有 | `CloseWindow("lock")`、提示「休息结束」「已恢复到进入锁屏前的工作现场。」 |
| 锁屏 | 退出 | 没有 | `CloseWindow("lock")` |
| 锁屏 | 舞台全屏开关 | 不变 | 暂停机的全屏来源随之暂停或恢复 |

规则细节：

- 锁屏进行中，预览与托盘的锁屏请求被拒绝。
- 计时用时间戳算，不用累加。`elapsed_ms = now - started_at - paused_total`。暂停期间记下暂停起点。
- 时长：正式取 `max(1, duration) × 60` 秒。预览取视频 60 秒、背景图 45 秒。
- 完成层文案：预览是「预览结束」与「这是一次预览，未计入休息时长。」。正式是「休息完成」与「已休息 mm:ss，工作现场已恢复。」。
- 退出提示：预览固定为「预览态可随时按 ESC 退出，不计入休息时长」。正式按退出方式取五种之一。按钮文字是「退出预览」或「退出」。
- 卡片与锁屏的内容拼装照搬 `startPrelock`、`startLockFor`、`showPopupCard`（`scheduler.ts:607-737`）与 `buildPlayer`（`player.ts:173-260`）。
- 取消锁屏后的重排照搬 `cancelLock`（`scheduler.ts:769-784`）。
- 节奏文案照搬 `scheduleText`（`src/mock/ops/shared-views.ts:107-115`）。

### 3.7 内容挑选与文案（`domain/pick.rs`、`domain/text.rs`）

内容挑选照搬 `pickContent()`（`scheduler.ts:557-590`），对应 R06-15：

- 视频：`showVideo` 不为假且 `contentVideo` 不等于 `none` 时才挑。顺序是指定 id、设置里的默认锁屏视频 `videoId`、第一条视频。
- 背景：指定了 id 且不是 `random`、`none` 时用它。否则随机挑一张，并与上次不同。随机结果记进调度运行时的 `last_random_bg_id`。
- 有视频时模式为 `video`，否则为 `image`。

文案函数都是纯函数：

| 函数 | 规则来源 |
|---|---|
| `fmt_clock` | `page-views.ts:25-30`，输出 `mm:ss` |
| `fmt_span` | `page-views.ts:32-41`，输出「N 秒」「N 分钟」或「N 分 M 秒」 |
| `pause_status_text`、`menu_pause_text` | `scheduler.ts:256-304`，五种状态文字 |
| `exit_hint` | `scheduler.ts:636-647`，五种退出方式 |
| `schedule_text` | `shared-views.ts:107-115` |
| `position_label` | `src/api/contract.ts:77-84` 的 `POSITION_LABELS`，逐字照搬 |
| `dot_state` | `scheduler.ts:306-322`，四态与优先级 |

### 3.8 应用层（`src-tauri/src/app/`）

**状态 `state.rs`**。`AppState { store, scheduler, session, toasts }` 放进 `Mutex` 后由 `app.manage` 托管。命令与心跳都只经它读写。

- `store` 是共享数据与版本号（`store.rs`）。它是纯结构，不依赖 tauri，可以单独测。
- `scheduler` 是调度运行时：暂停来源、每个提醒的下次触发与上次触发、间隔记录、时段抑制标记、上次随机背景。
- `session` 是当前会话。
- `toasts` 是提示条队列：入队、按 5.2 秒或 9 秒移除、按 id 移除。常量与 `src/api/contract.ts:56-59` 一致。

**心跳 `engine.rs`**。启动时用 `tauri::async_runtime::spawn` 起一个每秒一次的循环。每秒做五步：

1. 每 20 秒一次，或暂停时段配置刚变更时，跑 `check_pause_window`。进入或离开时段时弹对应提示条（文案同 `scheduler.ts:232-243`），广播调度视图。
2. 跑会话的 `tick`，逐个执行它返回的副作用事件。
3. 没有锁屏且未暂停时，跑调度的 `tick`，逐个执行事件。`Fire` 打开对应会话与窗口。
4. 会话或调度视图有变化时广播。
5. 刷新托盘。

`on_resume(handle)` 先立即跑一次第 1 到 5 步，再显示并聚焦今日任务。

**窗口 `windows.rs`**。

| 函数 | 行为 |
|---|---|
| `show_main(label)` | `show()`、`unminimize()`、`set_focus()` |
| `hide_main(label)` | `hide()`，并弹提示「已最小化到托盘」「左键点击托盘图标可再次打开设置中心。」 |
| `toggle_maximize(window)` | 已最大化则还原，否则最大化。然后发 `window://maximized` |
| `show_card(label, form, position, size)` | 见下 |
| `show_lock()` | `set_always_on_top(true)`、`maximize()`、`show()`、`set_focus()` |
| `hide_window(label)` | `hide()` |
| `show_toasts(position, size, card_rect)` | 见下 |

工作区取主屏：`primary_monitor()` 的 `work_area()`，物理像素除以 `scale_factor()` 得到逻辑像素。找不到主屏时返回错误并写日志，本次不开窗。

`show_card` 的角落卡形态：先 `set_size`，再按 3.2 后面的偏移表定位，然后 `set_focusable(false)`、`set_always_on_top(true)`、`show()`。不抢焦点。整屏形态：`set_focusable(true)`，尺寸与位置设成工作区，`set_always_on_top(true)`、`show()`、`set_focus()`。

卡片与提示条的定位偏移，照搬 `src/styles/corner.css:19-44`：

| 位置 | 卡片 | 提示条 |
|---|---|---|
| `bottomRight` | 距右 18、距下 66 | 与卡片同列，贴在卡片上方 10 像素。没有卡片时同卡片位置 |
| `bottomLeft` | 距左 18、距下 66 | 同上 |
| `topRight` | 距右 18、距上 18 | 与卡片同列，贴在卡片下方 10 像素。没有卡片时同卡片位置 |
| `topLeft` | 距左 18、距上 18 | 同上 |
| `center` | 工作区正中 | 卡片底边下方 10 像素处水平居中。没有卡片时在正中 |

尺寸上报的保护：会话打开 800 毫秒内没收到 `session_card_fit` 时，按 372×420 显示。提示条同理，超时按 372×120。

窗口事件在 `Builder::on_window_event` 里处理。`CloseRequested` 时调 `api.prevent_close()`，再按 3.2 处理。`Resized` 且窗口是 `board` 时发 `window://maximized`。

**托盘 `tray.rs`**。

- 图标取 `app.default_window_icon().cloned()`。`trayStyle` 为 `mono` 时把像素转成灰度。
- 圆点画在图标右下角，直径是图标边长的 22%。常态绿 `#07C160`，提醒中橙 `#E8A33D`，暂停灰 `#9AA09C`，护眼是绿点外加 2 像素的半透明绿环。直接改 RGBA 后用 `Image::new_owned` 生成新图标，再 `set_icon`。
- 悬停提示是「简颉 · {状态文字}」。
- 暂停项的文字是「{恢复所有提醒 或 暂停所有提醒} · {状态文字}」。
- `show_menu_on_left_click(false)`。左键抬起时 `show_main("settings")`。
- `refresh(handle)` 在每次会话、调度、共享数据变化后调用，更新图标、提示与暂停项文字。

退出确认：标题「退出程序」，正文「退出后托盘图标、全局热键和提醒引擎都会停止。」，类型 `Warning`，按钮 `OkCancelCustom("退出", "取消")`。回调里确认则 `app.exit(0)`。

**快捷键 `hotkeys.rs`**。

- `rebind(handle, config)` 先 `unregister_all()`，再按 `lockHotkey`、`pauseHotkey`、`boardHotkey`、`taskHotkey` 的顺序逐组 `on_shortcut`。
- 组合键字符串由数组用 `+` 连接。`Control` 换成 `Ctrl`，`Cmd` 与 `Win` 换成 `Super`。顺序保持修饰键在前、主键在后。
- 某组注册失败时改试默认组合。默认组合依次是 `Ctrl+Alt+L`、`Ctrl+Alt+P`、`Ctrl+Alt+B`、`Ctrl+Alt+T`。仍失败则写日志，并弹提示「热键 {组合} 已被其它程序占用」。
- `dispatch(handle, key)` 按 3.2 的生效条件判断后再执行。
- 重绑时机：启动时一次。共享数据提交后，`configApplied` 的四个热键与上次不同时再绑一次。

**装配 `mod.rs`**。插件注册 opener、dialog、autostart、global-shortcut。`setup` 里依次建托盘、绑热键、同步开机自启、启动心跳、显示今日任务。开机自启的同步规则：`configApplied.autoStart` 变化时调 `app.autolaunch().enable()` 或 `disable()`，失败只写日志。

**入口 `lib.rs`**。`run()` 改成先 `builder.build(context)`，再 `app.run(|handle, event| ...)`。`RunEvent::Resumed` 时调 `engine::on_resume`。`RunEvent::ExitRequested` 且 `code` 为空时调 `api.prevent_exit()`，因为窗口关闭不应退出程序。

### 3.9 前端

**入口 `src/main.ts`**。

1. 读地址栏的 `win` 参数。取值在七个 label 之内就用它，否则用 `settings`。
2. 写 `document.body.dataset.win`。在 Tauri 环境里再写 `dataset.host = "tauri"`。判断用 `isTauri()`，它从 `@tauri-apps/api/core` 导入。
3. 调 `installMock()`。Tauri 环境下接着按 3.4 的流程第 1 步同步共享数据。
4. 创建应用并挂载。样式列表末尾加 `./styles/host.css`，删掉三个已删除的样式文件。

**根组件 `src/App.vue`**。

- Tauri 环境：按 `win` 只渲染一个窗口根。根节点带 `data-win-root`。`settings`、`board`、`today`、`lock` 四个窗口再挂 `ConfirmDialog`。对应关系：`settings` 渲染 `SettingsWindow`，`board` 渲染 `BoardWindow`，`today` 渲染 `TodayWindow`，`lock` 渲染 `LockScreen`，`toast` 渲染 `ToastStack`，`popup` 与 `prelock` 渲染 `ReminderWindow`。
- 非 Tauri 且 `import.meta.env.DEV` 为真：渲染联调台 `src/dev/DevStage.vue`。
- 其它情况：渲染一行文字「请在简颉桌面应用里打开」。

**联调台 `src/dev/DevStage.vue`**。根节点带 `data-stage="dev"`。三个主窗口按 `shell.win` 用 `v-show` 叠放在舞台容器里，保留现在的 `#win-settings`、`#win-board`、`#win-tasks` 三个 id。浮层常挂：整屏页、角落卡、锁屏、提示条。再挂 `ConfirmDialog`。没有任务栏，也没有托盘菜单。它只给 `ui:cases` 与 `ui:regress` 用，生产构建里不存在。

**命令路由 `src/api/commands.ts`**。

- `contract.ts` 新增 `native` 分组，列出 3.4 的全部原生命令。
- `callCommand` 先查命令是否在这个分组里。在就走原生传输，否则走 Mock 传输。
- 原生传输在 Tauri 环境调 `invoke(name, args)`。在浏览器环境调 `src/mock/native.ts` 的 `nativeStub(name, args)`。
- 被拒绝的调用转成失败对象返回，不抛出。超时仍按现在的约定抛错。
- 新增 `sendNative(name, args)`：不查分组，直接走原生传输，不设超时，失败只写控制台。它给 `src/mock/` 里不需要返回值的地方用，例如推提示条。

**事件 `src/api/events.ts`**。`EVENT_NAMES` 新增 `dataChanged`、`sessionChanged`、`schedulerChanged`、`toastChanged`、`windowMaximized`、`videoModalChanged`（取值 `video://changed`，只在本地分发）。删除 `pageChanged` 与 `schedulerTick`。新增 `onTauriEvent(name, cb)`，直接订阅 Tauri 事件。

**Mock 装配 `src/mock/index.ts`**。浏览器环境照旧注入进程内传输与分发器，再装替身。Tauri 环境注入「同步包装后的传输」。事件源是本地分发器与 Tauri 事件的合并，取消订阅时两个来源一起退订。两个定时器删除。

**浏览器替身 `src/mock/native.ts`**。只在非 Tauri 环境加载。它不是规则实现，只是让既有用例与截图配方能在浏览器里跑：

- `data_*`：内存快照。提交后广播 `data://changed`，永不返回 `stale`。
- `scheduler_*`：内存里的暂停标记。状态文字只有「运行中」与「已暂停」。
- `session_*`：内存会话。倒计时与休息计时的推进照搬 `stepCorner()`（`scheduler.ts:787-810`）与 `advance()`（`player.ts:262-312`）。
- `window_*`：`window_open` 与 `window_close` 改联调台的 `shell.win`。`window_toggle_maximize` 翻转一个布尔值并广播 `window://maximized`。
- `toast_*`：沿用现在的提示条队列与驻留计时。
- `tray_get_state`、`app_quit`、`debug_*`：返回固定值或什么都不做。`debug_tray_item` 的 `lock` 与 `pause` 两项和 `debug_resume` 要真的执行，供联调台使用。

**共享数据同步 `src/mock/sync.ts`**。实现 3.4 的四步流程与待发提示条队列 `queueToast(cfg)`。提供 `registerRepublisher(domain, fn)`。六个域各注册一个重新发视图的函数：

| 域 | 注册的函数 |
|---|---|
| `settings` | `handlers/settings.ts` 的 `publish()` |
| `reminders` | `ops/shared-views.ts` 的 `notifyReminders()` |
| `library` | `handlers/library.ts` 的 `publish` |
| `templates` | `ops/shared-views.ts` 的 `notifyTemplates()` |
| `board` | `handlers/board.ts` 的 `publish(createCtx())` |
| `today` | `handlers/today.ts` 的 `publish` |

**预览拼装 `src/mock/ops/preview-views.ts`**。把 `pickContent`、`buildPlayer`、`buildPopupCard`、`buildPrelockCard` 集中到这里。只给替身与提醒管理的预览入口使用。

**命令上下文 `src/mock/context.ts`**。`ctx.toast()` 改成调 `queueToast(cfg)`。

**store 启动表 `src/stores/start.ts`**。

| 窗口 | 启动的 store |
|---|---|
| 每个窗口都有 | `shell`、`settings`、`scheduler` |
| `settings` 再加 | `reminders`、`library`、`templates` |
| `board` 再加 | `board` |
| `today` 再加 | `today`、`templates` |
| `popup` 再加 | `session`、`videoModal` |
| `prelock` 再加 | `session` |
| `lock` 再加 | `player`、`session`、`today` |
| `toast` 再加 | `toast` |
| 联调台 | 全部 |

启动后若控制台出现某个 store 未定义的错误，就把那个 store 加进该窗口的表。`installHotkeys()` 的调用删除。

**store 改动**。

- 新增 `useSessionStore`：`session_get` 拉取，订阅 `session://changed`。现在的页面与角落卡状态从 `useSchedulerStore` 移到这里。
- 新增 `useVideoModalStore`：`pages.get` 拉取视频弹窗状态，订阅本地事件 `video://changed`。`video-open` 与四条 `vm-*` 命令经它发出。
- `useSchedulerStore` 改成只镜像 `SchedulerView`。
- `usePlayerStore`：会话事件到达时把 `lock` 字段合并进本地状态。本地字段保留。
- `useToastStore`：改订阅 `toast://changed`。
- `useBoardStore`：新增 `maximized` 字段，订阅 `window://maximized`。
- `useShellStore` 不变。

**原生命令的发出规则**。视图不直接调 `src/api/`，一律经 store 的 `dispatch`：

- 会话类的十条命令经 `useSessionStore.dispatch`。它不处理返回值，状态只由 `session://changed` 事件更新。会话类命令是 `session_dismiss`、`session_snooze`、`session_cancel_lock`、`session_lock_now`、`session_lock_toggle`、`session_lock_seek`、`session_lock_complete`、`session_lock_exit`、`session_stage_fullscreen`、`session_card_fit`。
- `session_open_preview` 经 `useSessionStore.dispatch`，同上。
- `scheduler_pause` 与 `scheduler_resume` 经 `useSchedulerStore.dispatch`。返回值就是调度视图，照常替换。
- `window_open`、`window_close` 经 `useShellStore.dispatch`。`window_toggle_maximize` 经 `useBoardStore.dispatch`。它们返回 `null`，store 不替换视图。
- `toast_dismiss` 与 `toast_fit` 经 `useToastStore.dispatch`。
- 浏览器替身收到 `window_open` 时改调 Mock 的 `open-window`，收到 `window_close` 时改调 Mock 的 `minimize`。所以 Mock 的这两条命令保持联调台语义，不反过来调原生命令。

**视图改动要点**。

| 文件 | 改动 |
|---|---|
| `components/WinFrame.vue` | 标题栏及其里的品牌、标题、副标题元素加 `data-tauri-drag-region`。最小化与关闭都经 `shell.dispatch` 调 `window_close` |
| `views/board/BoardWindow.vue` | 最大化按钮经 `board.dispatch` 调 `window_toggle_maximize`。`data-max` 读 `board.maximized` |
| `views/pages/ReminderWindow.vue`（新） | `popup` 与 `prelock` 的根。`form` 为 `corner` 渲染 `CornerCard`，为 `fullscreen` 渲染 `PageScene`。内容变化后用 `nextTick` 加同步测量取卡片尺寸，调 `session_card_fit`。不用 `requestAnimationFrame`，隐藏窗口里它不触发 |
| `views/pages/PrelockPage.vue` | 删除本地倒计时。剩余秒数读会话视图的 `countdownSec`。归零不再发命令。稍后五个选项经 `session.dispatch` 改调 `session_snooze`，带 `minutes`。「取消锁屏」改调 `session_cancel_lock`。「现在锁屏」改调 `session_lock_now` |
| `views/pages/PopupPage.vue` | 卡片类型改用 `ReminderCardView` 的字段子集。「知道了」经 `session.dispatch` 改调 `session_dismiss` |
| `views/corner/CornerCard.vue` | 卡片类型同上。叉与「知道了」改调 `session_dismiss`。稍后、取消锁屏、现在锁屏三个动作同 `PrelockPage.vue` |
| `views/pages/PageScene.vue` | 开与关读 `useSessionStore`。「返回设置」先调 `session_dismiss`，再调 `window_open`，参数 `settings` |
| `views/corner/CornerLayer.vue` | 位置读卡片自己的 `position`。Tauri 环境下去掉四角定位，卡片铺满窗口 |
| `views/corner/ToastStack.vue` | 内容变化后测量高度并经 `toast.dispatch` 调 `toast_fit`。叉经 `toast.dispatch` 调 `toast_dismiss`。Tauri 环境下去掉四角定位 |
| `views/player/LockScreen.vue` | 「提醒已暂停」徽标改读 `useSchedulerStore`。退出方式改读会话视图的 `exitMethod`。音量与提示音开关读会话视图带出的字段。退出、休息完成、暂停继续、进度条拖动、全屏五个动作经 `session.dispatch` 改调对应的 `session_lock_*` 与 `session_stage_fullscreen` |
| `views/corner/VideoModal.vue` | 改读 `useVideoModalStore` |
| `views/settings/TabGeneral.vue` | 删除「启动后仅在托盘运行」一行。开机自启的说明改成「开机后自动启动简颉」 |
| `views/settings/SettingsWindow.vue` | 导航里的今日任务入口改调 `window_open`，参数 `today` |

**样式**。

- 新增 `src/styles/host.css`。Tauri 环境下 `.app-root` 与 `.win` 撑满窗口，去掉圆角、边框与阴影。透明窗口的 `body` 背景透明。`toast` 窗口的根容器宽 372 像素。
- `dock.css` 只保留窗口相关规则。删除 `#desktop`、`.stage`、`.dock`、`.dock-*`、`.dock-menu`、`.dock-pill`、`.dock-clock`。

### 3.10 删除清单

以下代码因本次变更而过时，一并删除。

前端文件：

- `src/layouts/DockBar.vue`、`src/layouts/BlankLayout.vue`
- `src/views/shell/TrayMenu.vue`、`DockPreviewMenu.vue`、`QuitCard.vue`
- `src/composables/useClock.ts`
- `src/mock/hotkeys.ts`、`src/mock/scheduler.ts`、`src/mock/handlers/scheduler.ts`
- `src/styles/tray-menu.css`、`quit-card.css`、`windows.css`

前端符号：

- `AppConfig.startTrayOnly`，以及 `FlagKey` 里的 `startTrayOnly`
- `ShellView` 只留 `win`、`settingsTab`、`hotkeyRecording`。其余 16 个字段删除
- `BoardView.maxed`。`MockShellState` 只留 `win`、`settingsTab`、`hotkeyRecording`。`MockSchedulerState` 整个删除
- 命令：`dock-preview`、`tray-click`、`tray-item`、`resume-reminders`、`quit`、`restart-app`、`clock-tick`、`board-max`、`scheduler-tick`、`scheduler.get`、`player-start`、`lock-preview`、`player-exit`、`player-complete`、`player-toggle`、`player-seek`、`p-full`、`page-popup`、`page-prelock`、`page-lock`、`page-back`、`pa-close`、`pa-cancel`、`pa-lock`、`pa-snooze`、`toast-dismiss`（改名成了原生命令 `toast_dismiss`）
- 调试接口的 `tick()`

Rust 文件与符号：

- `src-tauri/src/domain/reminder.rs`、`settings.rs`、`library.rs`。占位类型被 `model.rs` 的正式结构取代
- `model.rs` 里的 `Id` 与 `Timestamp` 新类型。新代码直接用 `String` 与 `i64`

验证工具：

- `tools/ui-check/cases/01.ts`、`cases/06.ts`、`cases/_06-helpers.ts`

保留不动：5 个 `ping_*` 探针命令、`domain/task_tree.rs`、`domain/markdown.rs`、`app/media.rs`、`repo/mod.rs`。它们之前就没有调用方，与本次无关。

### 3.11 验证策略

**第一层：Rust 规则单测**。命令是在 `src-tauri/` 下执行 `cargo test`。测试文件放 `src-tauri/tests/`。测试数据用一份从 `createSeedState()` 导出的 JSON 固件，由 `tools/dump-seed.ts` 生成一次并入库。规则测试的时钟由测试传入固定时刻。

**第二层：浏览器联调台**。先 `bun run dev`，再跑 `bun run ui:cases` 与 `bun run ui:regress`，地址都是 `http://localhost:1420`。回归从静态预览改成 dev server，因为联调台只在开发构建里存在。

`tools/ui-check/shim.ts`（新）把旧配方与旧用例里的任务栏操作换成等价调用：

| 旧操作 | 替代 |
|---|---|
| 点 `#dock-settings`、`#dock-board`、`#dock-tasks` | 调 `open-window`，`win` 取对应窗口 |
| 点 `#dock-preview` | 跳过 |
| 点 `#dock-preview-menu [data-act="page-popup"]` | 调 `session_open_preview`，`request` 为 `{ kind: 'popup' }` |
| 点 `#dock-preview-menu [data-act="page-prelock"]` | 调 `session_open_preview`，`request` 为 `{ kind: 'prelock' }` |
| 点 `#dock-preview-menu [data-act="page-lock"]` | 调 `session_open_preview`，`request` 为 `{ kind: 'lock' }` |
| 右键或左键 `#tray-btn` | 跳过 |
| 点 `[data-act="tray-item"][data-item="lock"]` | 调 `debug_tray_item`，`item` 为 `lock` |
| 点 `[data-act="tray-item"][data-item="pause"]` | 调 `debug_tray_item`，`item` 为 `pause` |
| 点 `#pause-pill` | 调 `scheduler_resume` |

`tools/ui-check/lib.ts` 的 `click`、`rclick`、`dblclick`、`hover`、`waitFor`、`exists`、`attr`、`count` 先查这张表。替代调用在页面里执行 `import('/src/api/commands.ts')` 后调 `callCommand`。

`tools/ui-check/regress.ts` 的四条规则：

1. 就绪判据改为 `[data-stage="dev"]`。
2. 通用前置只在配方第一步不是 `#dock-board` 或 `#dock-tasks` 时才点 `[data-tab="reminders"]`。
3. 作废清单不参与回归：模块 `01` 的全部配方，加 `00/shell` 与 `06/paused-dock`。它们的内容是任务栏与页面内托盘，已转真机验证。剩余 94 张继续回归。
4. `crop` 选择器为 `viewport` 的配方，本次截图与参考图都只取顶部 844 像素再比较。原因是参考图底部 56 像素是任务栏。`similarity` 增加一个可选的高度参数。

基线处理：删除 `baseline.json` 里三类键后重跑，自动重录。三类是：作废清单里的键；`02/settings-regions`、`02/tab-general-top`、`02/tab-general-bottom`、`02/theme-dark`（常规页少了一行）；全部整屏配方（比较区域变了）。

用例处理：

- `cases/02.ts`：把 `startTrayOnly` 全部换成 `cueStart`。它同样是没有连动的布尔开关，基准值是 `true`。替换后四条用例的语义不变。
- `cases/05.ts`、`07.ts`、`08.ts`、`09.ts`、`10.ts`：任务栏操作由 shim 接管。凡断言 `#dock` 的 `aria-current`、`#pause-pill`、`#tray-btn` 的 `data-state` 的行，直接删除。并在文件头注释加一句「任务栏相关断言已移到 windows.ts」。

**第三层：真机窗口用例**。`tools/ui-check/windows.ts`（新），命令 `bun run ui:windows`。它连接真机的调试端口，按地址里的 `win=` 参数找到各窗口，在页面里调命令并断言。

前置：设置环境变量 `WEBVIEW2_USER_DATA_FOLDER=C:/Users/n0tf0/.omp/tmp/jj-windows/uidir` 与 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`，在另一个终端执行 `bun run tauri dev`。

| 编号 | 操作 | 断言 |
|---|---|---|
| W01 启动后的窗口 | 启动完成即查 | 调试端口列出 7 个页面目标。`today` 的 `document.visibilityState` 为 `visible`。其余 6 个为 `hidden` |
| W02 打开看板 | `window_open`，`target` 为 `board` | `window_get_state("board")` 的 `visible` 与 `focused` 为真。`today` 的可见性不变 |
| W03 关闭即隐藏 | 在看板里调 `window_close` | `board` 的 `visible` 为假。调试端口里 `board` 目标仍在 |
| W04 托盘菜单项 | `debug_tray_item`，`item` 为 `settings` | `settings` 可见且聚焦 |
| W05 预提醒角落卡 | `session_open_preview`，`request` 为 `{ kind: 'prelock', form: 'corner', reminderId: 'r1' }` | `prelock` 可见。宽度不超过 420。横坐标大于 900，纵坐标大于 200 |
| W06 现在锁屏 | `session_lock_now` | `prelock` 不可见。`lock` 可见、聚焦、`maximized` 为真 |
| W07 锁屏挡住热键 | 锁屏开着时调 `debug_hotkey`，`key` 为 `task` | `today` 的可见性与聚焦都不变 |
| W08 退出锁屏 | `session_lock_exit` | `lock` 不可见 |
| W09 手动暂停与恢复 | 调 `scheduler_pause` 后查，再调 `scheduler_resume` 后查 | 暂停后 `paused` 为真，状态文字「已暂停」，托盘圆点 `paused`。恢复后「运行中」与 `normal` |
| W10 唤醒 | 先关掉今日任务，再调 `debug_resume` | `today` 可见且聚焦 |
| W11 快捷键处理 | `debug_hotkey`，`key` 为 `board` | `board` 可见 |
| W12 共享数据版本 | 用过期的 `baseRevision` 调 `data_commit` | 返回失败对象，`code` 为 `stale`，带 `stale` 快照 |
| W13 提示条窗口 | 调 `toast_push`，标题「测试提示」 | `toast` 可见，`toast_list` 长度为 1。6 秒后 `toast` 不可见 |

托盘右键菜单、圆点外观、真实按键的全局快捷键、退出确认框无法用调试端口验证。它们由主代理在真机上用桌面控制执行，截图存到 `.screenshots/<时间戳>/` 并逐张审核。六张：托盘图标常态、暂停态圆点、右键菜单展开、页面预览子菜单展开、退出确认框、锁屏最大化置顶。
## 4. 任务清单（WBS）

说明：

- Rust 命令都在 `src-tauri/` 下执行。其余命令都在仓库根执行。
- 骨架任务创建的空模块文件只写一行 `//!` 文档注释。它们在同一阶段内全部被后续任务填满。收口时检查没有空模块。
- 每个任务的验证命令通过后才能开始依赖它的任务。

### 前置：删除「启动后仅在托盘运行」（1 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| Z1 | 一次改完四个文件，删除 `startTrayOnly`：`src/api/types.ts` 删字段与 `FlagKey` 里的键；`src/mock/seed.ts` 删默认值；`src/mock/handlers/settings.ts` 删 `FLAG_KEYS` 里的键与第 94、97 行的连动；`src/views/settings/TabGeneral.vue` 删除绑定 `startTrayOnly` 的开关行（约 124 到 133 行）。四个文件必须同一次改完，否则类型检查不过 | `bun check` 无输出 | 无 | 1 |

### A 阶段：Rust 领域层（34 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| A0 | 新建 `tools/dump-seed.ts`：调用 `createSeedState()`，按 3.4 的 `SharedData` 取六个共享域，写到 `src-tauri/tests/fixtures/seed-shared.json` | `bun tools/dump-seed.ts` 后，`jq '.remindersSaved \| length'` 输出 5，`jq 'has("startTrayOnly")'` 对 `configApplied` 输出 false | Z1 | 1 |
| A1 | 骨架：`src-tauri/src/domain/mod.rs` 声明 `clock`、`text`、`pick`、`session`，去掉 `reminder`、`settings`、`library`。创建四个空模块文件 | `cargo check` 通过 | 无 | 1 |
| A2 | `src-tauri/src/domain/model.rs`：按 3.4 定义全部结构。枚举取值与前端字符串一致。删除 `Id`、`Timestamp` | `cargo check` 通过 | A0、A1 | 3 |
| A3 | 删除 `src-tauri/src/domain/reminder.rs`、`settings.rs`、`library.rs` | 三个文件不存在 | A1 | 1 |
| A4 | `src-tauri/tests/domain_test.rs`：改为三条测试。默认值（休息 20 分钟、右下角、浅色）、`AppConfig` 与 `Reminder` 的 JSON 往返、固件能完整反序列化且 `r1` 的提前时间是 300 | `cargo test --test domain_test` 输出 3 条通过 | A2、A3 | 1 |
| A5 | `src-tauri/src/domain/clock.rs`：`Clock` 接口与系统实现。`HH:MM` 解析成分钟数。跨夜时段判定。起止相同视为无时段。把时刻对齐到当天或次日的某个 `HH:MM:00` | `cargo check` 通过 | A1 | 2 |
| A6 | `src-tauri/src/domain/text.rs`：3.7 的八个文案函数 | `cargo check` 通过 | A1、A2 | 2 |
| A7 | `src-tauri/tests/rule_text.rs` | `cargo test --test rule_text` 通过。覆盖五种暂停文字、五种退出提示、两种节奏文案、`mm:ss` 与「N 分 M 秒」 | A6 | 1 |
| A8 | `src-tauri/src/domain/pick.rs`：内容挑选 | `cargo check` 通过 | A2 | 1 |
| A9 | `src-tauri/tests/rule_r06_content.rs` | `cargo test --test rule_r06_content` 通过。覆盖 R06-15 的四种取值 | A8 | 1 |
| A10 | `src-tauri/src/domain/scheduler.rs`：按 3.5 重写。运行时结构、全部规则函数、事件枚举 | `cargo check` 通过 | A2、A5 | 5 |
| A11 | `src-tauri/tests/rule_r06.rs` | `cargo test --test rule_r06` 通过。逐条覆盖 R06-01、02、03、04、05、07、08、09、10、11、13、14、16，另加错过 60 秒跳过与间隔改动重排 | A10 | 3 |
| A12 | `src-tauri/src/domain/session.rs`：按 3.6 重写。会话枚举、状态迁移、计时、视图拼装、副作用事件枚举 | `cargo check` 通过 | A6、A8、A10 | 6 |
| A13 | `src-tauri/tests/rule_r07.rs` | `cargo test --test rule_r07` 通过。覆盖 R07-06、08、09、10 | A12 | 2 |
| A14 | `src-tauri/tests/rule_r08.rs` | `cargo test --test rule_r08` 通过。覆盖 R08-02、03、06、13、23、24、25、27 | A12 | 3 |
| A15 | 阶段验证 | `cargo test` 全部通过；`cargo clippy -- -D warnings` 无输出 | A4、A7、A9、A11、A13、A14 | 1 |

### B 阶段：Rust 应用层（42 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| B0 | `src-tauri/Cargo.toml`：`tauri` 加 `features = ["tray-icon"]`。新增 `tauri-plugin-global-shortcut = "2"`、`tauri-plugin-dialog = "2"`、`tauri-plugin-autostart = "2"`、`tokio = { version = "1", features = ["time"] }`、`chrono = "0.4"`、`rand = "0.9"` | 文件内容与左列一致 | 无 | 1 |
| B0f | 命令链：`cd src-tauri && cargo fetch` | 退出码 0。`grep -c "tauri-plugin-autostart" Cargo.lock` 输出不少于 1 | B0 | 1 |
| B1 | `src-tauri/tauri.conf.json`：按 3.1 写七个窗口，删除 `main` | `jq '.app.windows \| length'` 输出 7；`jq -r '.app.windows[].label'` 依次是 today、settings、board、prelock、popup、lock、toast | 无 | 1 |
| B2 | `src-tauri/capabilities/default.json`：`windows` 列出七个 label。权限加 `core:window:allow-start-dragging` 与 `core:webview:allow-internal-toggle-devtools` | `jq '.windows \| length'` 输出 7；`jq '.permissions \| length'` 输出 4 | B1 | 1 |
| B3 | 骨架：`src-tauri/src/app/mod.rs` 声明 `engine`、`state`、`store`、`windows`。`src-tauri/src/app/commands/mod.rs` 声明 `data_cmd`、`scheduler_cmd`、`session_cmd`、`window_cmd`、`toast_cmd`、`tray_cmd`。创建十个空模块文件 | `cargo check` 通过 | B0f | 1 |
| B4 | `src-tauri/src/app/events.rs`：五个事件名的常量，与 `src/api/events.ts` 逐字一致。保留现有五个常量 | `cargo check` 通过 | B3 | 1 |
| B5 | `src-tauri/src/app/store.rs`：`SharedStore` 的 `pull`、`init`、`commit`。纯结构，不依赖 tauri | `cargo check` 通过 | A2、B3 | 2 |
| B6 | `src-tauri/tests/store_test.rs` | `cargo test --test store_test` 通过。覆盖：未初始化时 `revision` 为 0；`init` 两次只有第一次生效；`commit` 成功后 `revision` 加 1；版本不符返回 `stale` 与最新快照 | B5 | 1 |
| B7 | `src-tauri/src/app/state.rs`：`AppState` 与提示条队列。提示条常驻时长 5200 与 9000 毫秒 | `cargo check` 通过 | A10、A12、B5 | 2 |
| B8 | `src-tauri/src/app/windows.rs`：3.8 的七个函数与偏移表 | `cargo check` 通过 | B1、B3 | 4 |
| B9 | `src-tauri/src/app/tray.rs`：图标、圆点、灰度、菜单、事件分发、退出确认、`refresh` | `cargo check` 通过 | B4、B7 | 4 |
| B10 | `src-tauri/src/app/hotkeys.rs`：`rebind`、组合键字符串、默认回退、`dispatch` | `cargo check` 通过 | B4、B7 | 3 |
| B11 | `src-tauri/src/app/engine.rs`：每秒心跳、`on_resume`、副作用执行 | `cargo check` 通过 | B7、B8、B9 | 5 |
| B12 | `src-tauri/src/app/commands/data_cmd.rs`：`data_pull`、`data_init`、`data_commit` | `cargo check` 通过 | B11 | 2 |
| B13 | `src-tauri/src/app/commands/scheduler_cmd.rs`：`scheduler_get`、`scheduler_pause`、`scheduler_resume` | `cargo check` 通过 | B11 | 1 |
| B14 | `src-tauri/src/app/commands/session_cmd.rs`：3.4 的十二条 `session_*` | `cargo check` 通过 | B8、B11 | 2 |
| B15 | `src-tauri/src/app/commands/window_cmd.rs`：`window_open`、`window_close`、`window_toggle_maximize`、`window_get_state` | `cargo check` 通过 | B8 | 2 |
| B16 | `src-tauri/src/app/commands/toast_cmd.rs`：`toast_push`、`toast_dismiss`、`toast_list`、`toast_fit` | `cargo check` 通过 | B8、B11 | 1 |
| B17 | `src-tauri/src/app/commands/tray_cmd.rs`：`tray_get_state`、`app_quit`、`debug_tray_item`、`debug_hotkey`、`debug_resume` | `cargo check` 通过 | B10、B11 | 1 |
| B18 | `src-tauri/src/app/mod.rs`：装配。注册插件、托管状态、`setup`、窗口事件、菜单事件、托盘事件、全部命令 | `cargo check` 通过 | B4 到 B17 | 3 |
| B19 | `src-tauri/src/lib.rs`：`run()` 改为先建后跑，处理唤醒与退出请求 | `cargo check`、`cargo clippy -- -D warnings`、`cargo test` 三条全部通过 | B18 | 1 |
| B20 | 阶段冒烟命令链：设 3.11 的两个环境变量后 `bun run tauri dev`。此时前端还是旧页面，窗口内容报错是预期内的 | `curl -s http://127.0.0.1:9223/json/list \| jq -r '.[].url'` 列出 7 个带 `win=` 的地址。任务栏通知区出现托盘图标 | B19 | 1 |

### C 阶段：前端契约与 Mock 基座（24 点，含收口的 C12）

本阶段与 D、E 阶段进行期间，`bun check` 会报尚未适配的文件。每个任务只要求报错不涉及自己改的文件。三阶段全部完成后由 C12 统一验证。

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| C1 | `src/api/types.ts`：按 3.4 新增与改写类型。`ShellView` 只留三个字段。`BoardView` 删 `maxed`。`SettingsView` 新增 `appliedThemeMode`。新增 `PreviewRequest`、`SharedData`、`Snapshot`、`SessionView`、`ReminderCardView`、`LockSessionView`、`SchedulerView`、`ToastConfig`。`WindowName` 不变 | `bun check` 的报错里没有 `types.ts` | Z1 | 3 |
| C2 | `src/api/contract.ts`：新增 `native` 分组。删除 3.10 列出的 26 条命令。更新 `FLAT_COMMANDS` | `bun check` 的报错里没有 `contract.ts` | C1 | 2 |
| C3 | `src/api/commands.ts`：路由、原生传输、失败对象转换、`sendNative` | `bun check` 的报错里没有 `commands.ts` | C2 | 1 |
| C4 | `src/api/events.ts`：六个新事件名，删两个旧事件名，新增 `onTauriEvent` | `bun check` 的报错里没有 `events.ts` | 无 | 1 |
| C5 | 新建 `src/mock/republish.ts`：`registerRepublisher(domain, fn)` 与 `republishAll(changed)` | `bun check` 的报错里没有 `republish.ts` | 无 | 1 |
| C6 | 新建 `src/mock/sync.ts`：3.4 的四步流程、`queueToast`、`flushToasts`、`snapshotShared`、`applyShared` | `bun check` 的报错里没有 `sync.ts` | C2、C3、C4、C5 | 3 |
| C7 | 新建 `src/mock/ops/preview-views.ts`：集中四个预览拼装函数 | `bun check` 的报错里没有 `preview-views.ts` | 无 | 2 |
| C8 | 新建 `src/mock/native.ts`：浏览器替身 | `bun check` 的报错里没有 `native.ts` | C1、C2、C3、C4、C7 | 5 |
| C9 | `src/mock/context.ts`：`ctx.toast()` 改调 `queueToast` | `bun check` 的报错里没有 `context.ts` | C6 | 1 |
| C10 | `src/mock/handlers/index.ts`：传输外面套同步包装 | `bun check` 的报错里没有 `handlers/index.ts` | C6 | 1 |
| C11 | `src/mock/index.ts`：两种环境的装配，删除两个定时器 | `bun check` 的报错里没有 `mock/index.ts` | C6、C8、C9、C10 | 2 |
| C12 | 命令链：`bun check && bun run build`。它是 C、D、E 三个阶段的统一验证 | 两条都无报错，`dist/index.html` 生成 | C11、D15、E26 | 2 |

### D 阶段：Mock 适配（22 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| D1 | `src/mock/seed.ts`：`MockState` 按 3.4 调整。`MockShellState` 只留三个字段。删除 `MockSchedulerState`、`state.page`、`state.corner`、`state.scheduler`。`board` 删 `maxed`。新增 `state.schedulerView`（默认未暂停、文字「运行中」）与 `state.videoModal` | `bun check` 的报错里没有 `seed.ts` | C1 | 2 |
| D2 | `src/mock/handlers/shell.ts`：只留 `shell.get`、`open-window`、`close-window`、`minimize`、`settings-tab`。`open-window` 与 `minimize` 保持联调台语义，只改 `shell.win`，不调原生命令 | `bun check` 的报错里没有 `handlers/shell.ts` | C3、D1 | 2 |
| D3 | `src/mock/handlers/settings.ts`：删 `ensureNextFires` 与 `checkPauseWindow` 的调用。暂停与恢复改调 `scheduler_pause`、`scheduler_resume`。状态文字读本地缓存的调度视图。`buildSettingsView` 带出 `appliedThemeMode`，取 `state.configApplied.themeMode`。模块顶层注册 `settings` 域的重发函数 | `bun check` 的报错里没有 `handlers/settings.ts` | C3、C5、D1 | 2 |
| D4 | `src/mock/handlers/reminders.ts`：两个预览命令改调 `session_open_preview`，把编辑中的提醒对象放进 `request.reminder`。注册 `reminders` 域的重发函数 | 同上 | C3、C5、C7 | 1 |
| D5 | `src/mock/handlers/library.ts`：`lib-preview` 改调 `session_open_preview`，`request` 为 `{ kind: 'lock', itemId }`。注册 `library` 域的重发函数 | 同上 | C3、C5 | 1 |
| D6 | `src/mock/handlers/board.ts`：删 `board-max` 与视图里的 `maxed`。注册 `board` 域的重发函数 | 同上 | C3、C5、D1 | 1 |
| D7 | `src/mock/handlers/player.ts`：按 3.3 分流。会话类命令删除，改由视图经 `useSessionStore.dispatch` 调原生命令。窗口内的本地交互命令保留。`publish` 只发本地字段的变化 | 同上 | C3、D1 | 3 |
| D8 | `src/mock/handlers/pages.ts`：只留 `pages.get`、`toast.get`、`video-open`、`vm-close`、`vm-toggle`、`vm-mute`、`vm-max`。视频弹窗状态改用 `state.videoModal`，视图事件改发 `video://changed`。其余命令删除 | 同上 | C3、C4、D1、C7 | 2 |
| D9 | `src/mock/ops/page-views.ts`：只留视频弹窗的四个函数。其余移到 `preview-views.ts` | 同上 | C7、D8 | 1 |
| D10 | `src/mock/debug.ts`：`tick` 删除。`showCornerCard` 改调 `session_open_preview`，`form` 为 `corner`。`setPosition` 改完状态后重发 `settings` 域视图 | 同上 | C3、D8 | 2 |
| D11 | `src/mock/ops/reset.ts`：复位时清掉替身的会话、调度缓存与待发提示条 | 同上 | C8、D1 | 1 |
| D12 | `src/mock/ops/toast-queue.ts`：只给浏览器替身使用，去掉对调度模块的依赖 | 同上 | C8 | 1 |
| D13 | `src/mock/handlers/templates.ts`：模块顶层注册 `templates` 域的重发函数 | 同上 | C5 | 1 |
| D14 | `src/mock/handlers/today.ts`：模块顶层注册 `today` 域的重发函数 | 同上 | C5 | 1 |
| D15 | 命令链：删除 `src/mock/scheduler.ts`、`src/mock/handlers/scheduler.ts`、`src/mock/hotkeys.ts` | `bun check` 无输出 | D2 到 D14、E 全部 | 1 |

### E 阶段：视图与外壳（38 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| E1 | 新建 `src/stores/useSessionStore.ts`：`session_get` 拉取，订阅 `session://changed`。保留 `setView` 与 `registerViewSink('session', ..)` | `bun check` 的报错里没有 `useSessionStore.ts` | C2、C4 | 1 |
| E2 | `src/stores/useSchedulerStore.ts`：只镜像 `SchedulerView` | 同上 | C2、C4、E1 | 1 |
| E3 | `src/stores/usePlayerStore.ts`：合并会话视图与本地字段 | 同上 | C4、E1 | 2 |
| E4 | `src/stores/useToastStore.ts`：改订阅 `toast://changed` | 同上 | C4 | 1 |
| E5 | `src/stores/useBoardStore.ts`：新增 `maximized`，订阅 `window://maximized` | 同上 | C4 | 1 |
| E6 | `src/stores/start.ts`：按 3.9 的表裁剪。删除 `installHotkeys()` | 同上 | E1 到 E5、E28 | 1 |
| E7 | 新建 `src/views/pages/ReminderWindow.vue` | 同上 | C1、E1 | 1 |
| E8 | `src/views/pages/PageScene.vue`：读 `useSessionStore`。返回设置按钮的行为按 3.9 | 同上 | E1 | 2 |
| E9 | `src/views/pages/PopupPage.vue`：卡片类型改用 `ReminderCardView` 的字段子集。「知道了」经 `session.dispatch` 改调 `session_dismiss` | 同上 | C1、E1 | 1 |
| E10 | `src/views/pages/PrelockPage.vue`：删除本地倒计时。按钮按 3.9 改调会话命令 | 同上 | C1、E1 | 1 |
| E11 | `src/views/corner/CornerLayer.vue`：按 3.9 | 同上 | E1 | 1 |
| E12 | `src/views/corner/CornerCard.vue`：卡片类型同上。按钮按 3.9 改调会话命令 | 同上 | C1、E1 | 1 |
| E13 | `src/views/corner/ToastStack.vue`：按 3.9 | 同上 | C2、E4 | 1 |
| E14 | `src/views/player/LockScreen.vue`：按 3.9 | 同上 | E2、E3 | 3 |
| E15 | `src/views/board/BoardWindow.vue`：按 3.9 | 同上 | E5 | 1 |
| E16 | `src/components/WinFrame.vue`：按 3.9 | 同上 | C2 | 1 |
| E17 | `src/views/settings/SettingsWindow.vue`：今日任务入口改调 `window_open` | 同上 | C2 | 1 |
| E18 | `src/views/settings/TabGeneral.vue`：开机自启的说明文字改成「开机后自动启动简颉」 | 同上 | 无 | 1 |
| E19 | 新建 `src/dev/DevStage.vue`：按 3.9 | 同上 | E6、E8、E11、E13、E14 | 3 |
| E20 | 新建 `src/styles/host.css`：按 3.9 | 文件存在且被 `main.ts` 引入 | 无 | 1 |
| E21 | `src/styles/theme.css`：透明窗口的 `body` 背景透明。规则写在 `body[data-host="tauri"][data-win="popup"]`、`prelock`、`toast` 三个选择器上 | 同上 | E20 | 1 |
| E22 | `src/App.vue`：按 3.9 改成窗口根选择器 | `bun check` 的报错里没有 `App.vue` | C1、E7、E19 | 2 |
| E23 | `src/main.ts`：按 3.9。样式列表删三个文件、加 `host.css` | 同上 | C11、E20、E22 | 2 |
| E24 | 命令链：删除 `src/layouts/DockBar.vue`、`BlankLayout.vue`、`src/views/shell/TrayMenu.vue`、`DockPreviewMenu.vue`、`QuitCard.vue`、`src/composables/useClock.ts` | `grep -rn "DockBar\|BlankLayout\|TrayMenu\|DockPreviewMenu\|QuitCard\|useClock" src` 无输出 | E22、E23 | 1 |
| E25 | 命令链：删除 `src/styles/tray-menu.css`、`quit-card.css`、`windows.css` | 三个文件不存在 | E23 | 1 |
| E26 | `src/styles/dock.css`：只留窗口相关规则 | `grep -n "#desktop\|\.stage\|\.dock" src/styles/dock.css` 无输出 | E24、E25 | 1 |
| E27 | `src/composables/useTheme.ts`：配色取值改读 `settings.state.appliedThemeMode`，不再读草稿 | `bun check` 的报错里没有 `useTheme.ts` | C1、D3 | 1 |
| E28 | 新建 `src/stores/useVideoModalStore.ts`：按 3.9 | `bun check` 的报错里没有 `useVideoModalStore.ts` | C2、C4 | 1 |
| E29 | `src/views/corner/VideoModal.vue`：改读 `useVideoModalStore` | `bun check` 的报错里没有 `VideoModal.vue` | D8、E28 | 1 |

### F 阶段：验证工具（22 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| F1 | 新建 `tools/ui-check/shim.ts`：3.11 的替换表与查表函数。替换表的键是 11 个选择器 | `bun -e "import('./tools/ui-check/shim.ts').then(m => console.log(Object.keys(m.SHIM).length))"` 输出 11 | C12 | 2 |
| F2 | `tools/ui-check/lib.ts`：就绪判据改 `[data-stage="dev"]`。`DEFAULT_URL` 不变，联调台忽略地址参数。八个操作函数接 shim。`similarity` 加高度参数。`startPage` 签名不变 | `bun run ui:cases --only 03` 全部通过（03 组不依赖任务栏） | F1 | 2 |
| F3 | `tools/ui-check/overrides.ts`：`01/tray-reminding` 条目删除。`07/toasts` 里的 `act: "toast-dismiss"` 改成 `"toast_dismiss"`。其余 js 替换不变 | `bun run ui:regress --only 07` 不报「脚本步骤未登记」 | F2、D8 | 1 |
| F4 | `tools/ui-check/regress.ts`：3.11 的四条规则 | `bun run ui:regress --only 09` 输出 18 张且无「导航超时」 | F2、F3 | 2 |
| F5 | 命令链：删除 `tools/ui-check/cases/01.ts`、`cases/06.ts`、`cases/_06-helpers.ts` | 三个文件不存在 | F2 | 1 |
| F6 | `tools/ui-check/cases/02.ts`：`startTrayOnly` 全部换成 `cueStart` | `bun run ui:cases --only 02` 全部通过 | F2 | 1 |
| F7 | `tools/ui-check/cases/05.ts`：按 3.11 删任务栏断言 | `bun run ui:cases --only 05` 全部通过 | F2 | 1 |
| F8 | `tools/ui-check/cases/07.ts`：同上 | `bun run ui:cases --only 07` 全部通过 | F2 | 1 |
| F9 | `tools/ui-check/cases/08.ts`：同上 | `bun run ui:cases --only 08` 全部通过 | F2 | 1 |
| F10 | `tools/ui-check/cases/09.ts`：同上 | `bun run ui:cases --only 09` 全部通过 | F2 | 1 |
| F11 | `tools/ui-check/cases/10.ts`：同上 | `bun run ui:cases --only 10` 全部通过 | F2 | 1 |
| F12 | 新建 `tools/ui-check/windows.ts`：3.11 的 13 条真机用例。连接 `http://127.0.0.1:9223/json/list`，按地址里的 `win=` 找窗口 | `bun tools/ui-check/windows.ts` 输出 13 条 PASS | B20、C12 | 4 |
| F13 | `package.json`：`scripts` 加 `"ui:windows": "bun tools/ui-check/windows.ts"` 与 `"seed:dump": "bun tools/dump-seed.ts"` | `jq '.scripts["ui:windows"]'` 输出该命令 | A0、F12 | 1 |
| F14 | `tools/ui-check/accepted-deltas.md`：登记整屏配方「比较区域不含任务栏」。保留现有三条 | 文件里有该说明 | F4 | 1 |
| F15 | 基线重录命令链：从 `tools/ui-check/baseline.json` 删三类键，再跑 `bun run ui:regress` | 汇总行是「共 94 张，FAIL 0 张」 | F4、F14 | 1 |
| F16 | `tools/ui-check/README.md`：就绪判据、dev server 要求、`ui:windows` 的前置、作废清单 | 文件里有这四项 | F4、F12 | 1 |

### G 阶段：收口（6 点）

| 编号 | 内容 | 验证 | Depends | 点 |
|---|---|---|---|---|
| G1 | 全量验证命令链：`bun check`、`bun run build`、`cd src-tauri && cargo test && cargo clippy -- -D warnings`、`bun run ui:cases`、`bun run ui:regress`、`bun run ui:windows` | 六条的汇总行全部无 FAIL | F 全部 | 2 |
| G2 | 独立评审，委派 `reviewer`。评审不了时改派 `task` | 评审报告里没有高严重度缺陷未处理 | G1 | 1 |
| G3 | 真机截图审核：主代理用桌面控制拍 3.11 的六张图，逐张核对 | `.screenshots/<时间戳>/` 里有六张，且都已核对 | G1 | 2 |
| G4 | 清理命令链：停掉自己起的 1420、9223 进程。删除 `tools/ui-check/out/` 与 `C:/Users/n0tf0/.omp/tmp/jj-windows` | 端口空，目录不存在 | G3 | 1 |

## 5. 实施建议

### 5.1 技术选型

| 需求 | 方案 | 理由 |
|---|---|---|
| 本地时间的换算 | `chrono` 的 `Local` | 缓存里已有 0.4.45。不引入第二套时间库 |
| 每秒心跳 | `tokio::time::interval` 配合 `tauri::async_runtime::spawn` | 缓存里已有 tokio 1.53 与 1.54。Tauri 自带的运行时就是 tokio |
| 随机背景 | `rand` 0.9 | 缓存里已有。只在挑随机背景时用 |
| 托盘图标 | `app.default_window_icon()` 加像素改写 | 不需要 `image-png` 特性。圆点与灰度都是直接的像素运算 |
| 共享数据的其余三个域 | `serde_json::Value` 透传 | Rust 不解释模板、看板、今日任务的结构。规则仍在 Mock |
| 退出确认 | `tauri-plugin-dialog` 的消息框 | 缓存里已有。原生对话框不需要额外窗口 |
| 开机自启 | `tauri-plugin-autostart` | 官方插件。需要联网拉取一次 |
| 浏览器联调台 | 只在 `import.meta.env.DEV` 下编译 | 生产包里没有测试外壳。既有用例与截图配方的改动最小 |

### 5.2 与需求文档的冲突清单

本计划不改需求文档。下面九条是用户本次决定带来的变化，交付时提醒用户修订文档并补编号。

| 出处 | 文档现状 | 本次做法 |
|---|---|---|
| 01:251、09:307、10:28 | 同一时间只显示一个主窗口 | 三个主窗口各自独立 |
| 01 的任务栏规则 R01-02、R01-09、R01-13、R01-14 | 任务栏高亮、暂停胶囊、时钟、页面预览菜单 | 任务栏去掉。页面预览进托盘子菜单 |
| R01-04 | 托盘菜单固定六项 | 六项加一个「页面预览」子菜单 |
| R01-10、R01-11、R01-12 | 退出后显示退出卡片，可重新启动 | 确认后进程直接退出 |
| R02-07 | 「启动后仅在托盘运行」与开机自启连动 | 设置项删除 |
| 00:165 | 开机后打开设置中心 | 启动与唤醒都打开今日任务 |
| 08:370 | 锁屏期间盖住任务栏 | 最大化加置顶，任务栏可见 |
| R07-07 | 整屏页的「返回设置」 | 关闭预览页并打开设置中心 |
| 无编号 | 托盘单色、暂停热键、立即锁屏热键在原型里无效 | 本次都生效 |

### 5.3 假设与应急

| 假设 | 不成立时的做法 |
|---|---|
| 透明窗口在 Windows 上正常显示 | 若渲染成黑底或白底：整屏页形态改成与角落卡相同的小窗口，位置按弹窗位置，页面标签留在卡片顶部。改 `windows.rs` 的 `show_card` 一处 |
| 不可聚焦的卡片窗口里按钮能点 | 若点不动：显示后加一次 `set_focus()`。会抢一次焦点，交付报告写明 |
| `tauri-plugin-autostart` 能拉取 | 若拉取失败：从 `Cargo.toml` 去掉它，开机自启只保存取值。交付报告写明 |
| 窗口地址里的查询参数在打包后保留 | 若七个窗口都显示成设置中心：`url` 改成 `index.html#/win/<label>`，`main.ts` 改读地址的 hash |
| GNU 工具链能编译 `tray-icon` 与 `global-hotkey` | 若 `cargo check` 链接失败：保留完整错误，停下向用户报告。不自行更换工具链 |
| 调试端口能列出隐藏窗口 | 若列不全：W01 改成对七个 label 逐个调 `window_get_state`，都返回结果即通过 |
| 看板输入时的自动提交不影响输入 | 若出现卡顿或光标跳动：看板域的提交加 150 毫秒防抖。命令返回值不变，只延迟提交 |
| 整屏配方裁掉任务栏后分数稳定 | 若仍比基线低 0.03 以上：登记到 `accepted-deltas.md`，写明比较区域不含任务栏。不调阈值 |
| 真机上锁屏视频能在预建的隐藏窗口里自动播放 | 若不能播放：交付报告写明该限制。不改窗口配置 |

### 5.4 测试策略

| 层级 | 覆盖对象 | 命令 |
|---|---|---|
| 单元（Rust） | 调度 14 条规则、提醒页 4 条、锁屏 8 条、内容挑选、文案、共享仓库、模型往返 | `cargo test` |
| 集成（浏览器联调台） | 02 到 05、07 到 10 的窗口内规则：83 条用例。94 张截图配方 | `bun run ui:cases`、`bun run ui:regress` |
| 真机（Tauri 窗口） | 七个窗口的开关、托盘菜单项、暂停与恢复、唤醒、快捷键处理、共享数据版本、提示条窗口：13 条 | `bun run ui:windows` |
| 真机（桌面控制） | 托盘图标、右键菜单、子菜单、退出确认、锁屏置顶：6 张截图 | 人工执行并审核 |

两级用例都要实际运行并通过。`ui:cases` 与 `ui:regress` 这次都跑在 dev server 上。

## 6. 验收标准

- [ ] `bun run tauri dev` 启动后，今日任务窗口自动出现。托盘通知区有简颉图标。
- [ ] 托盘右键菜单有六项，加一个三项的「页面预览」子菜单。
- [ ] 托盘菜单能分别打开设置中心、计划看板、今日任务。三个窗口可以同时开着。
- [ ] 四组全局快捷键在真机上生效。组合键取自设置中心常规页。
- [ ] 关闭主窗口后窗口隐藏，右下角出现「已最小化到托盘」。进程仍在运行。
- [ ] 到点的弹窗型提醒在屏幕角落弹出独立窗口。到点的锁屏型提醒先弹预提醒窗口，倒计时归零后进入最大化并置顶的锁屏窗口。
- [ ] 从睡眠恢复后，今日任务窗口重新出现。
- [ ] 在看板里勾选任务，今日任务窗口与锁屏面板里同步变化。反过来也一样。
- [ ] 设置项「启动后仅在托盘运行」已不存在。
- [ ] `src/` 里搜不到 `DockBar`、`TrayMenu`、`QuitCard`、`startTrayOnly`。
- [ ] `src-tauri/src/domain/` 没有空模块文件。
- [ ] `cd src-tauri && cargo test` 全部通过，其中 `rule_r06`、`rule_r07`、`rule_r08`、`rule_r06_content`、`rule_text`、`store_test` 都有对应用例。
- [ ] `cd src-tauri && cargo clippy -- -D warnings` 无输出。非测试代码里没有 `unwrap()` 与 `expect()`。
- [ ] `bun check` 与 `bun run build` 无报错。
- [ ] `bun run ui:cases` 汇总是 83 条全部通过。
- [ ] `bun run ui:regress` 汇总是 94 张，FAIL 0 张。
- [ ] `bun run ui:windows` 输出 13 条 PASS。
- [ ] `.screenshots/<时间戳>/` 里有六张真机截图，并且都已核对。
- [ ] `invoke(` 与 `listen(` 仍只出现在 `src/api/commands.ts` 与 `src/api/events.ts`。
- [ ] 没有执行任何 git 写命令。没有改动 `docs/`。
