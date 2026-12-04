# 简颉桌面助手 · 前端移植（Mock 阶段）计划

总任务点：101（A 基座 45 · B 模块 46 · C 收口 10）

## 1. 功能概述

### 1.1 目标

把 OpenDesign 的单文件原型移植成真实可运行的 Vue 3 前端。界面在 Tauri 单窗口里运行，视觉、布局、交互、素材与原型一致。数据由可交互的 Mock 提供。交付运行、预览、验证三条命令。

### 1.2 范围

包含：

- 01–05、07–10 九个有界面模块的全部界面与交互。
- 06 的界面侧：提醒页、锁屏的打开与计时事件、暂停状态文字。Mock 里带一份内存版调度核心。
- 基座：命令通道、事件通道、Mock 框架、样式移植、共享组件。
- 验证工具：107 张参考截图的回归检查、按需求文档第 6 节写的界面用例。

不包含（需要系统能力，等 Rust 阶段）：原生托盘图标、全局热键注册（窗口失焦后仍生效）、系统锁屏、开机自启、目录选择框、关闭窗口后仍运行的提醒调度、电脑睡眠错过的提醒补发。Mock 阶段这些能力用页面内监听、提示条与页面内调度代替，见 3.7.3。

不修改：`docs/模块需求/`（含 `_tools/`，只读引用）、`src-tauri/src/` 下的 Rust 代码。

### 1.3 用户已确认的决定（2026-11-25）

| 事项 | 决定 |
|---|---|
| 窗口形态 | 单窗口模拟桌面。Tauri 只开一个普通窗口，里面是原型的桌面、任务栏、三个窗口和浮层。骨架里的四窗口配置改回单窗口。 |
| Mock 程度 | 可交互 Mock。`src/mock/` 用 TypeScript 按需求文档 5.2 写内存版规则，挂在 `src/api/` 命令通道后面。不落盘，重启回基准数据。Rust 完成后删除 `src/mock/` 并切回 Tauri 通道。 |
| 控件 | 设置页的下拉、开关、滑杆、数字、时间输入、弹窗用 Element Plus，样式变量对齐原型主色与圆角。布局、文案、交互规则不变。 |
| 需求文档 5.4 | 以最新的需求文档为准。处置见 3.7。 |
| 工作量 | 十个模块一次做完。 |

### 1.4 技术约束

- 运行环境：bun 1.4.4；Vue 3.5、Element Plus 2.14.8、Pinia 4.1.0；Tauri v2，本机是 `x86_64-pc-windows-gnu` 工具链。
- 新增依赖只有 `sass-embedded`（编译 `.scss`）；移除 `vue-router`（单窗口无路由）。
- 架构红线见 `AGENTS.md` 第 21–28 行，全部适用。本计划新增一条：业务规则只许出现在 `src/mock/` 里，`src/views`、`src/stores`、`src/components`、`src/layouts`、`src/composables` 里不许有规则判断。
- 编码规范见 3.10。

## 2. 调研来源

| 来源 | 关键发现 |
|---|---|
| 原型 `index.html`（5223 行，自文档定稿后未变） | CSS 7–861 行，静态 HTML 862–1307 行，JS 1308–5221 行。单页模拟桌面，无路由，无持久化。全部交互走 `data-act` 委托，约 100 个动作。页面内容全靠 innerHTML 模板渲染。 |
| 原型 `assets/` | `stock/` 5 张图约 1.2MB，`video/stretch-6297106.mp4` 3.1MB，两份 `credits.json`。只有 v1 有真实视频文件。 |
| `AGENTS.md` | 架构红线 21–28 行；模块→代码映射 57–72 行；命名 100–114 行；TS/Vue 规范 133–142 行；数据契约 144–147 行。 |
| `README.md` | 第 3 行写明「实现未启动」；第 23–35 行是目录规划。 |
| `docs/功能设计方案.md` 第 49–70 行、436–474 行 | 旧设计把任务栏写作「任务栏（原型 dock）」，托盘与热键归桌面 API，窗口分工表里没有任务栏窗口。 |
| `docs/模块需求/00…10-*.md` 与 `docs/测试用例/*.md` | 需求事实源。测试用例 294 条，界面层级（e2e）只有 6 条。 |
| 骨架现状 `src/`、`src-tauri/` | 8 个 store 与 5 个视图都是探针和占位；`src/api/` 只有 `ping_*`；`tauri.conf.json` 有 4 个窗口；路由是「DockBar 布局 + 子路由」。文件名与 AGENTS.md 映射表不一致。 |
| ref:DocsA（01/02/03 文档） | 三份文档的按钮表、规则表、5.4 缺陷、covers 行。covers 在 `01:321`、`02:349`、`03:337`。 |
| ref:DocsB（04/05/07 文档） | 试播走锁屏预览；模板只存标题与层级；提醒页四种表现受「弹窗位置」支配。covers 在 `04:249`、`05:297`、`07:327`。 |
| ref:DocsC（08/09/10 文档） | 锁屏六区与 8 条入口；看板 Markdown 方言；今日清单与锁屏面板同源。covers 在 `08:420`、`09:384`、`10:274`。 |
| ref:DocsD（06 文档与测试用例） | 调度要给前端的 8 类触发点与暂停五态文字；基准数据在原型 1371–1461 行；测试文档与原型有 6 处取值不一致。 |
| ref:ProtoJs（原型 JS 全文） | 状态块 1348–1369；函数分组与行号；动作表；定时器清单；显隐机制；不可达代码清单。 |
| `docs/模块需求/_tools/`（只读） | `cdp.ts` 导出 `openPage()`；`shots/NN.ts` 共 107 张配方。97 张只依赖 DOM 结构与 `data-*` 钩子，10 张调用原型内部函数。 |
| `node_modules/@tauri-apps/api/window.d.ts`、`src-tauri/gen/schemas/desktop-schema.json` | 窗口 API 与权限标识存在（本计划单窗口，只用默认权限）。 |

行号说明：标了「ref:」的行号来自调查盘点，动手前以实际文件为准。其余行号是主代理本次读原文核实的。

## 3. 方案

### 3.1 产物清单与目录

执行完成后的前端目录。「(模块)」表示该文件由 B 阶段对应模块的任务负责。

```text
src/
  main.ts                         装配：Pinia、Element Plus、样式、Mock、store 启动
  App.vue                         原型 body 的结构：DockBar + BlankLayout + 应用级弹窗
  api/
    types.ts                      数据与视图状态类型
    contract.ts                   命令分组表（运行时）与命令入参/返回类型（类型级）、事件名
    commands.ts                   callCommand()：invoke 的唯一出口，可注入传输实现
    events.ts                     onEvent()：listen 的唯一出口，可注入事件源
  mock/
    index.ts                      installMock()：注入传输与事件源，启动模拟服务
    state.ts                      MockState 单例
    seed.ts                       基准数据，逐字段照搬原型 1371–1461 行
    context.ts                    传给处理函数的 ctx
    emitter.ts                    本地事件分发
    scheduler.ts                  调度与暂停机（模拟 Rust 的常驻逻辑）
    hotkeys.ts                    页面内组合键监听（模拟全局热键）
    media.ts                      提示音与白噪音（WebAudio）、封面截取
    debug.ts                      window.__jjMock 场景接口
    ops/task-ops.ts               任务树算法（05/09/10 共用）
    ops/markdown.ts               Markdown 解析与序列化
    handlers/
      index.ts                    用 import.meta.glob 收集各模块 handler，类型上要求命令全覆盖
      shell.ts (01)  settings.ts (02)  reminders.ts (03)  library.ts (04)
      templates.ts (05)  scheduler.ts (06，只含 scheduler-tick)  pages.ts (07)
      player.ts (08)  board.ts (09)  today.ts (10)
  stores/
    useShellStore.ts (01)  useSettingsStore.ts (02)  useRemindersStore.ts (03)
    useLibraryStore.ts (04)  useTemplatesStore.ts (05)  useSchedulerStore.ts (06/07)
    usePlayerStore.ts (08)  useBoardStore.ts (09)  useTodayStore.ts (10)
    useToastStore.ts (07 提示条)
    start.ts                      按顺序启动全部 store（load + onEvent），只由 App.vue 调用
  composables/
    useTheme.ts                   按已生效配色设置 body[data-theme] 与 html.dark
    useClock.ts                   任务栏时钟，30 秒刷新
    useDialogs.ts                 应用级弹窗的打开状态（任务详情弹窗）
    useConfirm.ts                 确认框的 Promise 接口
    useEscapeStack.ts             Esc 按层关闭的优先级栈
  layouts/
    DockBar.vue (01)              #desktop：.stage（放三个窗口）+ #dock 任务栏
    BlankLayout.vue               浮层容器，只放一个 slot
  components/
    AppIcon.vue  icons.ts         原型 ICONS 表（1316–1341 行）与 <AppIcon name>
    WinFrame.vue                  .win 外壳：.win-bar 标题栏 + .win-body
    TaskTree.vue                  任务行，09/10/05 共用
    MdEditor.vue                  Markdown 文本域
    ConfirmDialog.vue             #dlg-confirm
    TaskDetailDialog.vue          #dlg-today，10 与 05 共用
  styles/
    od-layout.css base.css dock.css controls.css settings.css board.css library.css
    corner.css page.css player.css dialogs.css tray-menu.css quit-card.css
    board-lines.css reminders.css today.css player-v2.css prealert-v2.css theme.css
    windows.css element-overrides.scss
    modules/01-shell.css … 10-today.css   各模块的补充与覆盖（模块任务自建）
  views/
    shell/    DockPreviewMenu.vue TrayMenu.vue QuitCard.vue                       (01)
    settings/ SettingsWindow.vue TabGeneral.vue TabLock.vue TabData.vue           (02)
              TabReminders.vue ReminderList.vue ReminderEditor.vue               (03)
              TabVideo.vue TabBackground.vue LibraryPanel.vue LibraryDetail.vue   (04)
              TabTodayTpl.vue TemplateList.vue TemplateEditor.vue                 (05)
    board/    BoardWindow.vue LaneColumn.vue TaskEditDialog.vue LaneDialog.vue
              GroupDialog.vue MdImportDialog.vue MdExportDialog.vue               (09)
    today/    TodayWindow.vue TemplateAppendDialog.vue                            (10)
    player/   LockScreen.vue VideoStage.vue VideoReel.vue VideoPicker.vue
              TaskRail.vue CompleteLayer.vue                                      (08)
    pages/    PageScene.vue PopupPage.vue PrelockPage.vue                         (07)
    corner/   CornerLayer.vue ToastStack.vue CornerCard.vue VideoModal.vue         (07)
public/assets/stock/*.jpg  public/assets/video/*.mp4  两份 credits.json         演示素材
tools/ui-check/
  lib.ts        打开页面、执行步骤、断言、相似度比较
  regress.ts    跑 docs 里的 107 张配方并比较相似度
  cases.ts      跑界面用例
  cases/flows.ts                  跨模块链路用例（C.2 补）
  overrides.ts  10 张脚本配方的替换脚本与默认页签前置步骤
  cases/00.ts … 10.ts                                                           (模块任务自建)
  accepted-deltas.md              视觉差异登记
  README.md                       运行前提与不参与 tsc 的说明
```

删除的骨架文件：`src/router/`、`src/config/app.ts`、`src/stores/{settings,reminder,scheduler,taskTree,today,library,player,shell}.ts`、`src/views/*` 的占位视图、`src/components/ModulePlaceholder.vue`（C.3 删）、`public/tauri.svg`。

### 3.2 分层与数据流

```mermaid
flowchart LR
  V["views / components / layouts"] -->|"读 state、调 dispatch"| S["stores（镜像）"]
  S --> C["api/commands.ts"]
  C -->|"注入"| M["src/mock/handlers"]
  M --> ST["src/mock/state.ts"]
  M -->|"emit"| E["api/events.ts"]
  E -->|"onEvent"| S
```

规则：

1. 视图只做三件事：渲染 store 里的状态、把用户操作交给 `store.dispatch(命令名, 入参)`、保存纯界面状态（哪个页签选中、哪个弹窗开着、输入框文字、看板最大化）。
2. store 只有三种方法：`load()` 拉取并整体替换 state；`dispatch<N>(name, args)` 调命令并用返回值整体替换 state；`onEvent()` 订阅事件并替换 state。store 里没有 if 业务分支，没有 computed 推导业务值。
3. 命令通道：`commands.ts` 默认传输实现是 `invoke(name, args)`。Mock 模式下 `installMock()` 用 `setCommandTransport()` 换成内存调用。`invoke` 字面量只出现在 `commands.ts`。
4. 事件通道：`events.ts` 默认事件源是 `listen(name, cb)`。Mock 模式换成 `emitter.ts`。`listen` 字面量只出现在 `events.ts`。
5. Mock 开关：`import.meta.env.VITE_USE_MOCK !== 'false'` 即启用 Mock。不建 `.env` 文件，默认就是 Mock。
6. 每个会改数据的命令处理函数按固定顺序做三件事：改 `state.ts` 里的状态；`ctx.emit()` 发对应事件；返回该模块的视图。视图里的文字（节奏说明、进度、状态文字、倒计时）全部由 Mock 算好，前端只显示。
7. 定时器只许出现在 `src/mock/`（模拟 Rust 的调度）和两处纯显示（任务栏时钟、`<video>` 的进度同步）。
8. Esc 关闭顺序沿用原型 4826–4843 行：舞台全屏 → 视频弹窗 → 锁屏 → 提醒页 → 托盘菜单 → 预览菜单 → 确认框。各浮层组件挂载时向 `useEscapeStack()` 登记自己的优先级和处理函数。

### 3.3 契约

#### 3.3.1 类型（`src/api/types.ts`）

按下面的定义逐项落盘。字段名用 camelCase，枚举值跟随需求文档与原型的取值原文。

```ts
export type Id = string;
export type WindowName = 'settings' | 'board' | 'today';
export type SettingsTab = 'general' | 'reminders' | 'lock' | 'video' | 'image' | 'today' | 'data';
export type ThemeMode = 'light' | 'dark' | 'system';
export type PopupPosition = 'bottomRight' | 'bottomLeft' | 'topRight' | 'topLeft' | 'center';
export type TrayStyle = 'color' | 'mono';
export type Lang = 'zh-CN' | 'ja-JP' | 'en-US';
export type ExitMethod = 'button' | 'esc' | 'click' | 'doubleClick' | 'hotkey';
export type HotkeyKey = 'lockHotkey' | 'pauseHotkey' | 'boardHotkey' | 'taskHotkey';
export type FlagKey = 'autoStart' | 'startTrayOnly' | 'pauseWindow' | 'cueStart' | 'cueEnd';
export type ValueKey = 'lang' | 'themeMode' | 'trayStyle' | 'position' | 'pauseFrom' | 'pauseTo'
  | 'videoId' | 'duration' | 'exitMethod' | 'volume' | 'cueVolume';
export type TrayDotState = 'normal' | 'reminding' | 'paused' | 'eyecare';
export type PauseSource = 'manual' | 'window' | 'stage';
export type ToastKind = 'ok' | 'warn' | 'eye';
export type IconName = 'plus' | 'close' | 'check' | 'clock' | 'edit' | 'chevron' | 'down' | 'grip'
  | 'play' | 'pause' | 'code' | 'columns' | 'sliders' | 'keyboard' | 'bell' | 'lock' | 'palette'
  | 'data' | 'video' | 'image' | 'text' | 'box' | 'eye' | 'trash' | 'folder' | 'list' | 'add';

/** 设置取值。每个字段在界面上的含义见 02 文档 5.1。 */
export interface AppConfig {
  autoStart: boolean; startTrayOnly: boolean; pauseWindow: boolean; cueStart: boolean; cueEnd: boolean;
  lang: Lang; themeMode: ThemeMode; trayStyle: TrayStyle; position: PopupPosition;
  lockHotkey: string[]; pauseHotkey: string[]; boardHotkey: string[]; taskHotkey: string[];
  pauseFrom: string; pauseTo: string;          // 'HH:MM'
  videoId: string;                             // 默认锁屏视频 id，空串表示未指定
  duration: number;                            // 休息时长，分钟，1–180
  exitMethod: ExitMethod; volume: number; cueVolume: number;
  snooze: number[];                            // 稍后选项，分钟，1–120，最多 6 个
  boardLines: 1 | 2 | 3;                       // 看板分组行数，取消时还原
}

export type ReminderKind = 'lock' | 'popup';
export type ReminderMode = 'fixed' | 'interval';
export type ReminderField = 'name' | 'gap' | 'from' | 'to' | 'advance' | 'contentVideo'
  | 'contentBg' | 'popupHold' | 'title' | 'preBody' | 'body' | 'showVideo';
/** 视频选择的两个特殊值：随机轮换、不显示。其余取值是内容库 id。 */
export const RANDOM_CONTENT = 'random';
export const NO_VIDEO = 'none';
export interface Reminder {
  id: Id; name: string; kind: ReminderKind; enabled: boolean; mode: ReminderMode;
  gap: number;                                 // 间隔，分钟，5–180
  from: string; to: string;                    // 生效时段
  times: string[];                             // 定时的多组时间点
  advance: number;                             // 提前时间，秒，0–3600，仅锁屏型
  title: string; preBody: string; body: string;
  showVideo: boolean; contentVideo: string; contentBg: string;
  popupHold: number;                           // 弹出时长，秒，0 表示不自动收起
}
export interface ReminderView extends Reminder { scheduleText: string; }
export interface RemindersView { reminders: ReminderView[]; selectedId: Id; canDeleteSelected: boolean; }

export type LibraryKind = 'video' | 'image';
export interface LibraryItem {
  id: Id; type: LibraryKind; title: string; cover: string; src: string;
  duration: number; tip: string; alt: string;  // 时长单位秒
}
export interface LibraryView {
  items: LibraryItem[]; defaultVideoId: string | null; defaultVideoTitle: string; dirPath: string;
}

export type TaskLevel = 1 | 2 | 3;
export interface TaskItem { id: Id; title: string; level: TaskLevel; done: boolean; }
/** 直接子任务的完成情况；没有子任务为 null。 */
export interface TaskView extends TaskItem { children: { done: number; total: number } | null; }
export interface Template { id: Id; name: string; items: TaskItem[]; }
export interface TemplatesView { templates: Template[]; selectedId: Id; }
export interface TemplateAppendView {
  templateId: Id;
  items: { itemId: Id; title: string; level: TaskLevel; inToday: boolean }[];
  checkedIds: Id[]; canAppend: boolean; countText: string;
}

export type LaneMode = 'card' | 'md';
export interface LaneView {
  id: Id; name: string; color: string; row: number; folded: boolean; mode: LaneMode;
  tasks: TaskView[]; done: number; total: number;
}
export interface BoardView {
  lanes: LaneView[]; lines: 1 | 2 | 3; laneWidth: number; maxed: boolean; done: number; total: number;
}
export interface TodayView { items: TaskView[]; done: number; total: number; dateText: string; markdownMode: boolean; }
export interface PlayerView {
  open: boolean; preview: boolean; mode: 'video' | 'image'; kicker: string; when: string;
  title: string; body: string; img: string; bg: string; alt: string; mediaTitle: string;
  durationSec: number; elapsedSec: number; playing: boolean; muted: boolean; volume: number;
  whiteNoise: boolean; stageFullscreen: boolean; tasksOpen: boolean; complete: boolean;
  completeTitle: string; completeText: string; autoCloseLeft: number; exitHint: string; exitButtonText: string;
  videos: LibraryItem[]; videoIndex: number; videoPlaying: boolean;
  videoDuration: number; videoElapsed: number; videoHasFile: boolean;
}
export interface PageCardView {
  kind: ReminderKind; title: string; preBody: string; body: string;
  position: PopupPosition; positionLabel: string; countdownSec: number; holdSec: number;
  snooze: number[]; reminderId: Id; titleCount: number;
}
export interface PageSceneView { open: boolean; variant: 'popup' | 'prelock'; card: PageCardView | null; }
export interface CornerCardView {
  open: boolean; reminderId: Id; kind: ReminderKind; title: string; text: string;
  position: PopupPosition; countdownSec: number; snooze: number[]; videos: LibraryItem[];
}
export interface ToastItem {
  id: string; kind: ToastKind; title: string; body: string; sticky: boolean; actionLabel: string | null;
}
export interface ShellView {
  win: WindowName | null; appQuit: boolean; dirty: boolean; theme: 'light' | 'dark';
  paused: boolean; pauseReason: PauseSource | null; pauseStatusText: string; pillText: string;
  menuPauseText: string; pausedUntil: string | null; dotState: TrayDotState;
  trayMenuOpen: boolean; previewMenuOpen: boolean; settingsTab: SettingsTab;
  position: PopupPosition; toasts: ToastItem[]; hotkeyRecording: HotkeyKey | null;
  clock: string; boardMaxed: boolean;
}
export interface SettingsView {
  config: AppConfig; dirty: boolean; pauseStatusText: string; libraryDir: string; version: string;
}
```

固定常量写在 `src/api/contract.ts`，视图与 Mock 都引用它，禁止各处写死数字：

```ts
export const MAX_TASK_DEPTH = 3;
export const MAX_TITLE_LEN = 48;
export const MAX_QUICK_TASK_LEN = 80;
export const MAX_LANE_NAME_LEN = 24;
export const MIN_GAP_MINUTES = 5;
export const MAX_GAP_MINUTES = 180;
export const MAX_ADVANCE_SEC = 3600;
export const MIN_REST_MINUTES = 1;
export const MAX_REST_MINUTES = 180;
export const MAX_SNOOZE = 6;
export const MIN_SNOOZE_MINUTES = 1;
export const MAX_SNOOZE_MINUTES = 120;
export const MIN_LANE_WIDTH = 240;
export const MAX_LANE_WIDTH = 600;
export const DEFAULT_LANE_WIDTH = 360;
export const TOAST_MS = 5200;
export const TOAST_STICKY_MS = 9000;
export const COMPLETE_AUTO_CLOSE_SEC = 15;
export const PREVIEW_LOCK_SEC = 60;
export const PREVIEW_IMAGE_SEC = 45;
export const POPUP_HOLD_OPTIONS = [10, 20, 30, 0] as const;
export const LANE_COLORS = ['#07C160', '#576B95', '#A56A00', '#6B6B6B', '#7B5EA7', '#C0392B'];
export const POSITION_LABELS: Record<PopupPosition, string> = {
  bottomRight: '桌面右下角', bottomLeft: '桌面左下角', topRight: '桌面右上角',
  topLeft: '桌面左上角', center: '屏幕中央',
};
```

#### 3.3.2 命令契约

命令 id 直接采用原型 `data-act` 的取值（没有动作名的用「模块.动词」）。这样 107 张截图配方的点击目标与命令名一一对应，covers 行也能拿来核对。`src/api/contract.ts` 导出：

```ts
export type CommandGroup =
  | 'shell' | 'settings' | 'reminders' | 'library' | 'templates'
  | 'board' | 'today' | 'pages' | 'player' | 'scheduler' | 'toast';
export const COMMAND_GROUPS: Record<CommandGroup, readonly string[]>;
```

各组必须列全：`mock/handlers/index.ts` 用 `Record<string, Handler>` 接收，缺键在类型检查阶段报错，运行期出现多余键直接抛错。

规则：

1. 返回值统一是该模块的视图对象。多处共用的状态（今日清单同时给 10 与 08 面板）额外带 `also?: Partial<Record<CommandGroup, unknown>>`，由 `commands.ts` 把附带视图推给对应 store；界面不跨组件传值。
2. 失败返回 `{ ok: false, message }`，`commands.ts` 统一转成提示条；界面不写错误文案。
3. 只有 3.6 各模块简报里列出的命令存在，别处不得新增；新增先改 `COMMAND_GROUPS` 再实现 handler 与调用方。
4. 每个分组都额外有一个 `<group>.get`（无参，返回该组视图），store 的 `load()` 只调它。`scheduler.get` 返回 `{ nextFireAt: Record<Id, number> }`，供验证脚本读取。

#### 3.3.3 事件契约

```ts
export const EVENT_NAMES = {
  shellChanged: 'shell://changed',
  settingsChanged: 'settings://changed',
  reminderChanged: 'reminder://changed',
  templatesChanged: 'templates://changed',
  libraryChanged: 'library://changed',
  taskTreeChanged: 'task-tree://changed',
  todayChanged: 'today://changed',
  schedulerTick: 'scheduler://tick',
  playerChanged: 'player://changed',
  pageChanged: 'page://changed',
  toastPush: 'toast://push',
} as const;
```

载荷是同名视图对象，`toastPush` 载荷是 `ToastItem`。Mock 每次改状态后按顺序发：本域视图 → 受影响的其他域视图 → 最后 `shell://changed`（脏标记、暂停文字、圆点、高亮都从它来）。前端收事件只替换缓存缓存，不触发命令。

#### 3.3.4 Mock 语义

只许写在 `src/mock/handlers/` 下，视图不得重算。

1. 种子：`seed.ts` 逐字段照搬原型 1371–1461 行的提醒 r1–r5、内容 v1–v5 与 b1–b5、看板 l1–l4 与 t1–t10、今日 n1–n4、模板 tp1–tp3，以及 `AppConfig` 默认值（原型 1361–1367 行）。r3 `enabled=false`、l4 `folded=true`、只有 v1 带 `src`。新建 id 用 `i` + 时间戳 36 进制。
2. 三份设置状态：`configSaved`（上次保存）、`configDraft`（编辑中）、`configApplied`（生效值）。`dirty` = draft 与 saved 深比较。`settings-save`：saved ← draft，applied ← draft，dirty=false。`settings-apply`：applied ← draft，saved 与 dirty 不动。`settings-cancel`：draft ← saved，applied ← saved，dirty=false。**即时生效的只有 `themeMode` 与 `position`**（R02-08 要求配色与弹窗位置立刻可见）：改这两项时同时写 draft 与 applied；取消时两者一起回滚。其余字段（时长、音量、退出方式、热键、稍后选项、时段、自启等）只在保存或应用后进入 applied。
3. 脏标记只有四类来源（02:280）：设置取值、开关、看板分组行数、提醒列表。内容库、模板、看板任务与分组、今日清单即时生效，不计脏标记，取消也不还原（与 04:199、05:236、09:320 的「计入未保存」冲突处按 02:280 取，交付报告列明）。
4. 提醒：`reminders` 数组即草稿，`remindersSaved` 是保存快照，预览用草稿内容。`rem-add` 追加并选中，提示条「已新增锁屏提醒 / 已新增弹窗提醒」，默认值锁屏 60 分 + 提前 60 秒、弹窗 45 分 + 30 秒。`rem-del` 仅当 ≥2 条时弹确认，删后选第一条并算改动；只剩 1 条时按钮禁用并提示「至少保留一条提醒」。`gap` 按单位换算后夹 5–180 分钟，`advance` 夹 0–3600 秒，`title` 超 48 字截断，`{remaining}` 插在传入的光标位置。
5. 暂停机照搬原型 1986–2057 行：`pauseAll` 只记第一个原因；`resumeAll(reason)` 只在原因匹配或强制时清空。状态文字：未暂停且时段开关打开且在时段内 → `时段内自动暂停`；未暂停 → `运行中`；manual → `已暂停`；stage → `全屏播放中`；window → `暂停到 HH:MM`。胶囊：`提醒已暂停` / `全屏中 · 提醒暂停` / `已暂停至 HH:MM`。圆点优先级：锁屏 `eyecare` > 暂停 `paused` > 有提醒展示 `reminding` > `normal`。用户手动恢复后若仍在时段内，记 `suppressedWindow`，本时段不再自动暂停，且状态文字显示 `运行中`。
6. 时段检查每 20 秒一次，跨夜比较照原型 2030–2040 行；起止相同视为无时段；关掉开关时若正被时段暂停立刻恢复。
7. 调度：每秒 tick，按启用的提醒算下次触发。间隔型 = 上次触发 + `gap` 分钟且落在生效时段内；定时型 = 今天未来最近的时间点，多组各算。锁屏型 `advance>0` 时提前 `advance` 秒弹角落预提醒卡，倒计时归零或点「现在锁屏」进正式锁屏；`advance=0` 直接进锁屏。弹窗型到点弹角落卡，停留 `popupHold` 秒自动收起（0 为不收起）。暂停中、退出态不触发；错过超过 60 秒的跳过不补；保存设置或提醒后重算，已过去的间隔不补。稍后把该提醒下次触发设为 now+分钟，页面关闭并提示；暂停期间到点则丢弃不补。
8. 内容挑选（R06-15）：指定了视频/背景就用指定的；视频未指定用 `config.videoId`，为空取第一条视频；背景未指定随机且与上一次不同；`showVideo=false` 或无可用视频 → 背景图模式。
9. 任务树算法只写一份（`handlers/task-ops.ts`），05/09/10 三个 handler 都调它：`toggle` 连带全部后代并重排（完成项移到同级未完成项之后，子树随父移动）；`setLevel` 限制 1–3 并带整棵子树；`remove` 连带子树；`addChild` 插在该条之后、层级 min(父+1,3)；`add` 追加末尾一级；Markdown 按「缩进两格降一级、`- [x]` 完成、最多三级」解析与导出。
10. 看板行分配：切行数按分组顺序平均分配到 1/2/3 行（R09-04），允许空行；宽度全组共用，夹 240–600。
11. 模板追加：默认勾选「今日没有同名」的条目，已有同名标 `inToday` 且不可勾；追加时按勾选顺序重算层级接到今日末尾，重名跳过，返回「已追加 N 条 / 跳过 M 条」。
12. 内容库导入是演示导入：新增一条「新导入的视频」或「新导入的背景图」，封面复用茶歇图；删除默认锁屏视频后取剩余第一条；删空时 `defaultVideoId=null`，说明行显示「未指定」；标题即时生效。
13. 提示音与白噪音用 WebAudio 生成（原型 3151–3178 行的三音/双音；噪声用循环缓冲），不依赖素材文件。
14. 调试接口 `window.__jjMock`：`state`、`seed()`、`showCornerCard(id)`、`openVideoModal(id)`、`toast(payload)`、`setAdvance(id, sec)`、`clearToday()`、`setPosition(pos)`、`tick()`。只给验证脚本用，界面代码不引用。

#### 3.3.5 骨架改造

1. `src-tauri/tauri.conf.json`：`app.windows` 改为单窗口 `label:"main"`、`title:"简颉 · 桌面助手"`、`width:1440`、`height:900`、`minWidth:1180`、`minHeight:760`、`center:true`、`decorations:true`（保留系统标题栏，保证能拖动与关闭窗口；原型里的窗口标题栏作为界面元素仍然保留）；删掉 `page-overlay`。`build`、`bundle` 段不动。
2. `src-tauri/capabilities/default.json`：`windows` 改为 `["main"]`，权限保留 `core:default`、`opener:default`。
3. `index.html`：`<body data-theme="light">`。
4. `package.json`：新增 `"check":"vue-tsc --noEmit"`、`"ui:regress":"bun tools/ui-check/regress.ts"`、`"ui:cases":"bun tools/ui-check/cases.ts"`；依赖加 `sass-embedded`，移除 `vue-router`。`tsconfig.json` 保持只含 `src/**`，**不把 `tools/`、`docs/**/_tools/` 纳入**（它们用 bun 直接运行，且引用了 `Bun` 全局）。
5. `src/main.ts`：顺序为 Element Plus →（条件）`installMock()` → pinia → `startStores()` → `mount('#app')`；不再安装 router；引入 `element-overrides.scss`。
6. `vite.config.ts`：`server.watch.ignored` 追加 `'**/tools/**'`。

### 3.4 视觉移植

#### 3.4.1 CSS 拆分

把原型 `<style>`（7–861 行）按原注释分段整段抄到下列文件，选择器、属性、数值全部保持原样，最后统一过一遍格式化。顺序即 `main.ts` 里的引入顺序，后面的覆盖前面：

| 原型行 | 目标文件 | 内容 |
|---|---|---|
| 8–67 | `styles/od-layout.css` | `@layer od-layout` 布局原语（原样保留 `@layer`） |
| 69–108 | `styles/theme.css` | `:root` 与 `body[data-theme="dark"]` 变量、html/body 基础、`.grow`、`.sr-only`、焦点样式、`.od-icon` |
| 110–168 | `styles/dock.css` | `#desktop`、`.stage`、`.win`、窗口标题栏、`.dock*`、`.tray*`、`.pause-pill`、`.dock-menu` |
| 169–231 | `styles/controls.css` | `.btn`、`.input`、`.select`、`.switch`、`.seg`、`.range`、`.set-row`、`.chip`、`.icon-btn`、`.field` 等通用件 |
| 232–282 | `styles/settings.css` | `.set-layout`、`.set-nav`、`.set-scroll`、`.set-actions`、`.panel`、`.hotkey` |
| 283–333 | `styles/board.css` | `.board*`、`.lane*`、`.task*`、`.progress-badge` |
| 334–383 | `styles/library.css` | `.lib*`、`.cc*`、`.detail*` |
| 384–425 | `styles/corner.css` | `.corner`、`.toast*` |
| 426–492 | `styles/page.css` | `.page-scene`、`.ps-*` |
| 493–531 | `styles/player.css` | 播放器基础 |
| 532–552 | `styles/dialogs.css` | `.dialog`、`.dlg-*`、`.code-area` |
| 553–563 | `styles/tray-menu.css` | `.tray-menu`、`.tm-*` |
| 564–569 | `styles/quit-card.css` | `.quit-card` |
| 570–581 | `styles/board-lines.css` | 分组行数与拖拽 |
| 582–634 | `styles/reminders.css` | 提醒列表与编辑器 |
| 635–659 | `styles/today.css` | 今日清单 |
| 660–808 | `styles/player-v2.css` | 播放器 v2（舞台、预览条、任务面板、完成层、选择层） |
| 809–859 | `styles/prealert-v2.css` | 角落卡 v2 |

新增 `styles/windows.css`：主窗口尺寸（`#win-settings` 1088px、`#win-board` 1180×764 与最大化、`#win-tasks` 760px）与 `.stage` 的居中规则，从原型 113–120、636 行搬来并按单窗口 1440×900 调好（`.stage` 内三个窗口重叠居中，靠 `hidden` 切换，与原型一致）。

`styles/element-overrides.scss`：

1. `--el-color-primary` 等变量指向 `theme.css` 既有的 `--accent`、`--border`、`--fg` 等；圆角用 `--el-border-radius-base: 8px`。
2. `.el-select`、`.el-input`、`.el-input-number`、`.el-switch`、`.el-slider` 的尺寸对齐原型控件高度 32px、字号 13px；`.el-slider__runway` 高度 4px 与原型一致。
3. `ElDialog` 的覆写：`.el-overlay` 背景色 `rgba(0,0,0,.32)`；`.el-dialog` 圆角 14px、`--el-dialog-padding-primary: 0`，头部/主体/底部用原型的 `.dlg-head`、`.dlg-body`、`.dlg-foot` 结构，卡片 id 用 `#dlg-confirm` 等原 id（`ElDialog` 把 `id`/`class` 透传到对话框卡片），保证截图配方 `#dlg-*` 裁剪仍命中。
4. 深色：沿用 `html.dark` 类，同时给 `body[data-theme="dark"]` 写一遍，保证 EP 暗色变量与原型的 `body[data-theme]` 变量同时生效。

判断标准：浏览器里 `bun run dev` 打开后，任一界面在 1440×900 下的截图与 `docs/模块需求/images/` 同名图肉眼基本一致；差异只允许出现在 3.4.3 声明的替换处。

#### 3.4.2 素材

把原型 `assets/stock/*.jpg`（5 张）与 `assets/video/stretch-6297106.mp4` 复制到 `public/assets/stock/`、`public/assets/video/`，文件名不变，两份 `credits.json` 一起复制。`seed.ts` 里的 `cover`/`src` 路径改为 `/assets/...`（Vite 从 `public` 根提供）。只有 v1 有 `src`，其余视频 `src` 为空串，播放器按「封面 + 计时」模拟，`videoHasFile=false` 时隐藏全屏按钮。

#### 3.4.3 与原型的有意差异（其余一律保持一致）

1. 设置页与弹窗里的原生控件换成 Element Plus（用户决定）：`select` → `ElSelect`、`switch` → `ElSwitch`、`range` → `ElSlider`、`number` → `ElInputNumber`、`time` → `ElTimeSelect`、8 个 `<dialog>` → `ElDialog`、`.input[type=search]` 保留原生。控件外层保留原型的 `.set-row`、`.set-label`、`.set-control` 结构与文案。
2. 原生 `select` 换掉后，原型 `data-act="value"` 的 `change` 委派不再存在，改由组件 `@change` 调命令；但**元素上仍要保留 `data-act`、`data-key`/`data-field` 属性**，因为截图配方用它们定位（例如 `[data-act="hotkey"][data-key="lockHotkey"]`、`[data-act="rem-seg"][data-field="mode"]`）。
3. 原型把提醒列表、泳道、今日清单等容器清空后由 JS 拼 HTML；Vue 版由组件渲染，但**容器 id/class 与行级 class 必须逐字相同**（`#rem-list`、`.rem-item`、`#lanes`、`.lane`、`.lane-head`、`.task[data-task][data-level]`、`.check`、`.task-title`、`.subprog`、`#today-list`、`.pl-reel`、`.pl-vcard`、`#p-tasks-list`、`.pl-task` 等），这是 107 张截图回归能用的前提。
4. 内联 `style` 一律改成 class；原型 209–212 行那种 `style="--od-icon-size:12px"` 的写法由 `AppIcon` 的 `size` prop 生成同样的内联变量。
5. 不实现原型里的死代码：`#today-boot` 引导面板（DOM 缺失）、`preview-toast` 预览按钮、`S.theme`/`S.trayMenuOpen` 之类只写不读的字段。`S.vals.lockMode` 不进契约（不做系统锁屏）。

### 3.5 应用外壳

`src/App.vue` 的结构固定为（顺序即叠放顺序）：

```vue
<template>
  <DockBar />
  <BlankLayout>
    <PageScene />
    <LockScreen />
    <CornerLayer />
  </BlankLayout>
  <TrayMenu />
  <DockPreviewMenu />
  <QuitCard />
  <TaskDetailDialog />
  <ConfirmDialog />
</template>
```

- `DockBar.vue`：`#desktop > .stage(#win-settings / #win-board / #win-tasks) + #dock`。三个窗口用 `v-show` 按 `shell.win` 切换并保留各自内部状态；`appQuit` 时整个 `#dock` 与 `.stage` 隐去，只留 `QuitCard`。
- 每个窗口组件用 `WinFrame` 包一层，`WinFrame` 提供 `.win`、`.win-bar`、`.win-in` 与最小化/关闭按钮，按钮触发 `close-window`。
- `BlankLayout.vue`：`position: fixed; inset: 0; pointer-events: none`，子元素各自 `pointer-events: auto`，这样整屏提醒页的透明背景不会吞掉桌面交互（与原型 `figure#page-scene` 一致）。
- `startStores()`（`src/stores/start.ts`）：按 `shell → settings → reminders → library → templates → board → today → player → pages → toast` 的顺序 `await load()`，再逐域 `onEvent()` 订阅；返回的取消函数存进模块级数组，供 HMR 与卸载时清理。只在 `App.vue` 调一次（`onMounted`），组件不自行 `load()`。

### 3.6 模块简报与命令清单

每个模块任务的交付物一致：该模块的 store、views、`mock/handlers/<模块>.ts`、`styles/modules/NN-*.css`、`tools/ui-check/cases/NN.ts`。下面只列各模块**必须存在**的命令、状态归属与验收要点；界面细节以对应需求文档为准，DOM 钩子以原型为准。

#### 01 托盘、任务栏与窗口（ref:DocsA 01 段；原型 972–1010、1174–1203、964–969 行）

- store：`useShellStore`（`ShellView`）。写 `shell.ts` handler。
- 组件：`layouts/DockBar.vue`、`views/shell/DockPreviewMenu.vue`、`views/shell/TrayMenu.vue`、`views/shell/QuitCard.vue`。
- 命令（本模块实现）：`open-window`、`close-window`、`minimize`、`dock-preview`、`tray-click`、`tray-item`、`resume-reminders`、`quit`、`restart-app`、`clock-tick`、`settings-tab`（页签状态在 `ShellView` 里，所以由本模块的 handler 实现）。本模块还负责发送 `page-popup`、`page-prelock`、`page-lock`、`player-start`、`pause-toggle` 这些命令，但它们的实现归 07、08、02。
- 规则：三个入口互斥高亮；收起窗口后 `win=null`，三个入口都不高亮（修 01:286）；页面预览菜单三项，点任一项先收菜单再开页面，不改 `win`；托盘菜单六项分三组，暂停项右侧五种状态文字，Esc 与点外部收起；胶囊只在暂停时出现，点击恢复；圆点四态；退出走确认框，确认后 `appQuit=true`，只剩退出卡片；`restart-app` 回到设置中心并提示「简颉已启动」。托盘右键菜单与页面预览菜单都渲染在任务栏内的浮层容器里，用绝对定位向上弹出（原型同此）。
- 全局热键：`mock/hotkeys.ts` 监听页面 `keydown`，按 `config.boardHotkey/taskHotkey/lockHotkey/pauseHotkey` 匹配；锁屏打开时只响应 `lockHotkey`（对应「按热键退出」），整屏页打开时热键不响应。
- 验收钩子：`#dock`、`#dock-settings`、`#dock-board`、`#dock-tasks`、`#dock-preview`、`#dock-preview-menu [data-act="page-*"]`、`#pause-pill`、`#dock-clock`、`#tray-btn[data-state]`、`#tray-menu [data-act="tray-item"][data-item="*"]`、`#quit-card`、`.set-actions`。

#### 02 设置中心（ref:DocsA 02 段；原型 867–891、1732–1825、4116–4600 行）

- store：`useSettingsStore`（`SettingsView`）。写 `settings.ts` handler。
- 组件：`views/settings/SettingsWindow.vue`、`TabGeneral.vue`、`TabLock.vue`、`TabData.vue`。
- 命令（本模块实现）：`flag`、`value`、`value-live`、`value-press`、`value-flag`、`hotkey`、`hotkey-set`、`hotkey-cancel`、`check-update`、`pause-toggle`、`snooze-add`、`snooze-del`、`snooze-set`、`snooze-reset`、`lib-path`、`cfg-export`、`cfg-import`、`cfg-reset`、`settings-save`、`settings-apply`、`settings-cancel`、`export-copy`。`lock-preview` 由本模块的按钮发出，实现在 08（`player-start` 的预览分支）；`settings-tab` 实现在 01。
- 规则：默认页签 `general`（修 02:313）；未保存标记只由 draft≠saved 决定，无改动时「应用」「保存」双禁用并变灰；保存/应用/取消语义见 3.3.4 第 2 条；关掉「开机自启」时「启动后仅在托盘运行」连动关闭且禁用；配色选「跟随系统」时监听 `matchMedia('(prefers-color-scheme: dark)')` 并落到 `body[data-theme]`；热键录入必须含 Ctrl/Alt/Shift，只按修饰键继续等待，Esc 取消，成功提示「热键已更新」，无修饰键提示「需要组合键」；暂停时段填不完整时不改值并提示「请填完整的暂停时段」；稍后选项 1–120 分钟去重升序、上限 6、下限 1；数据页「导入」用一个内置示例配置逐项覆盖并计入未保存；「重置」恢复设置与提醒与模板，保留看板、今日、内容库标题，确认框文案追加「看板、今日清单与内容库标题会保留」；`check-update` 固定提示「已是最新版本」；`lib-path` 只提示「选择内容文件夹（桌面端接入后可用）」。
- 验收钩子：`#set-nav .nav-item[data-tab]`、`#set-scroll`、`#set-scroll .panel`、`[data-key="startTrayOnly"]`、`[data-act="hotkey"][data-key="lockHotkey"]`、`#pause-status`、`#dirty`、`.set-actions [data-act="settings-save"]`、`#dlg-export`、`#dlg-confirm`。

#### 03 提醒管理（ref:DocsA 03 段；原型 1633–1745、3826–3912 行）

- store：复用 `useSettingsStore` 的 `reminders` 片段？不：单独 `useRemindersStore`（`RemindersView`），`settings.ts` 只管配置。保存/取消时 handler 同步两份草稿。
- 组件：`views/settings/TabReminders.vue`、`ReminderList.vue`、`ReminderEditor.vue`。
- 命令：`rem-select`、`rem-on`、`rem-add`、`rem-del`、`rem-seg`、`rem-time-add`、`rem-time-del`、`rem-time`、`rem-field`、`rem-var`、`rem-preview`、`rem-lock-preview`。
- 规则：清单行显示「名称 + 类型与节奏」两行文案（`定时提醒 · 12:30` / `间隔提醒 · 每 45 分钟（09:30–18:00）`），由 Mock 生成 `scheduleText`；类型新增时定死，编辑区不提供切换；锁屏型显示「提前时间」「弹出内容 · 视频」，弹窗型显示「提醒间隔」「生效时段」「弹出时长」；`单位` 下拉为 秒/分钟/小时，换算后夹 5–180 分钟，小时仅在能被 60 整除时保留，其余回落分钟；时间组可增删，默认 `12:00`，全删后显示「还没有时间点，先添加一组。」；标题输入 48 字上限并实时显示计数；`{remaining}` 插在当前光标；预览按类型打开预提醒页或弹窗页，并标注「当前未保存」。其余见 3.3.4 第 4 条。
- 验收钩子：`#rem-list .rem-item[data-id]`、`#rem-edit`、`.rem-head`、`[data-act="rem-seg"][data-field="mode"]`、`[data-field="gap"|"from"|"to"|"advance"|"popupHold"]`、`[data-act="rem-time-add"]`、`[data-act="rem-var"]`、`[data-act="rem-add"][data-kind]`、`[data-act="rem-del"]`、`#dlg-confirm`。

#### 04 内容库（ref:DocsB 04 段；原型 1826–1858、2260–2334、4428–4470 行）

- store：`useLibraryStore`（`LibraryView`）。写 `library.ts` handler。
- 组件：`views/settings/TabVideo.vue`、`TabBackground.vue`、`LibraryPanel.vue`、`LibraryDetail.vue`。
- 命令：`lib-search`、`lib-import`、`lib-import-done`、`lib-select`、`lib-preview`、`lib-bind`、`lib-delete`、`lib-field`。
- 规则：两个页签共用布局，各有独立搜索词，切页签清空；标题即时过滤，空态「没有匹配的内容…」；条数 `N 条内容`；默认锁屏视频卡片左上角带「锁屏」；详情区显示预览图、标题输入、时长或来源、试播、设为锁屏视频（已绑定时禁用并显示「已用于锁屏」+ 对勾）、删除；删除前确认，文案按类型换「视频 / 背景图」；背景页无绑定按钮；试播把内容交给锁屏预览（视频 60 秒、背景图 45 秒，`preview=true`），退出后回到原选中项。
- 验收钩子：`[data-act="settings-tab"][data-tab="video"|"image"]`、`[data-act="lib-import"]`、`.lib-grid .cc[data-id]`、`.lib-detail`、`[data-act="lib-select"][data-id="v2"]`、`#dlg-confirm`。

#### 05 今日任务模板（ref:DocsB 05 段；原型 1859–1928、4055–4115 行）

- store：`useTemplatesStore`（`TemplatesView`）。写 `templates.ts` handler。
- 组件：`views/settings/TabTodayTpl.vue`、`TemplateList.vue`、`TemplateEditor.vue`。
- 命令（本模块实现）：`tpl-select`、`tpl-add`、`tpl-capture`、`tpl-del`、`tpl-name`、`tpl-md`、`tpl-item-new`、`tpl-item-save`、`tpl-item-delete`、`tpl-item-toggle`、`tpl-item-child`、`tpl-append-open`、`tpl-append-tpl`、`tpl-append-toggle`、`tpl-append-all`、`tpl-append-none`、`tpl-append-ok`。模板条目的增删改与今日任务分开命名（今日用 `todo-*` / `today-task-*`，见 10），两套逻辑共用 A.6 的算法。
- 规则：模板只存名称与条目（标题/层级/模板内勾选），不存优先级与日期；新建 =「新模板」+ 一条「第一件事」并选中；用今天清单生成 = 复制标题与层级，命名「今日清单 N 条」；名称清空变「未命名模板」；删除先确认，删后选剩余第一条，空态「还没有模板，先新增一个。」；卡片与 Markdown 双向同步（同一份数据）；追加弹窗默认勾「今天没有同名」，已有同名标「今日已有」不可勾，0 勾时「追加」禁用；追加后提示「已追加 N 条（来自「模板名」）」，有跳过时追加「，跳过 M 条」；Esc 与点外部关闭弹窗。
- 验收钩子：`[data-act="settings-tab"][data-tab="today"]`、`#tpl-list`、`#tpl-edit`、`#tpl-todo`、`[data-act="tpl-md"]`、`[data-act="tpl-add"]`、`[data-act="tpl-capture"]`、`#dlg-tpl-append`、`#dlg-today`、`#dlg-confirm`。

#### 06 提醒调度（ref:DocsD 1–2 节；原型 1986–2057 行）

- store：无界面 store，文字与圆点都进 `ShellView`；调度状态写在 `mock/handlers/scheduler.ts`。
- 组件：无。交付物是 `mock/handlers/scheduler.ts` + `tools/ui-check/cases/06.ts`。
- 命令：只有 `scheduler-tick`（测试用，立即跑一次判定，等价于等到下一次 tick）。
- 依赖 A 阶段已建的暂停机；本任务补齐：调度循环、`nextFireAt` 计算、到点分发（角落卡 / 锁屏 / 预提醒）、稍后与取消重算、内容挑选、错过跳过、保存后重算、`suppressedWindow`。
- 验收要点：把 `r2` 的 `gap` 改成 5 分钟并把 `nextFireAt` 设为 now 后 1 秒（用 `window.__jjMock` 调 `tick` 或直接改 state），1 秒内出现角落弹窗卡；暂停后不出现；恢复后按新规则重排；`r1`（锁屏型，提前 300 秒）把 `advance` 改成 5 秒，5 秒后出现预提醒卡，倒计时归零进锁屏。

#### 07 提醒页面与提示条（ref:DocsB 07 段；原型 1013–1047、2808–3178 行）

- store：`useSchedulerStore`（`CornerCardView`、`PageSceneView`）、`useToastStore`（`ToastItem[]`）。
- 组件：`views/pages/PageScene.vue`、`PopupPage.vue`、`PrelockPage.vue`、`views/corner/CornerLayer.vue`、`CornerCard.vue`、`ToastStack.vue`、`VideoModal.vue`。
- 命令（本模块实现）：`page-popup`、`page-prelock`、`page-lock`、`page-back`、`pa-close`、`pa-cancel`、`pa-lock`、`pa-snooze`、`corner-close`、`video-open`、`vm-close`、`vm-toggle`、`vm-mute`、`vm-max`、`toast-dismiss`。`page-lock` 直接发 `player-start({ preview:true, reminderId:'r1' })`；`pa-lock` 发 `player-start({ preview:false })`。
- 规则：整屏页透明底，卡片位置由 `config.position` 五选一决定，左上角标签同步写「弹窗页面 / 预提醒页面 · <位置名>」；弹窗页显示当前时间与「N 秒后自动收起」（`popupHold=0` 时「不自动收起」），归零自关；预提醒页大倒计时每秒减一、≤5 秒转警示色、归零进锁屏，`{remaining}` 按剩余时间实时替换（修 07:298）；整屏页五条关闭路径（知道了 / 返回设置 / 叉 / 点卡片外空白 / Esc）；角落卡同一时间只显示一张，两种形态（预提醒带倒计时与稍后 chips；弹窗带视频缩略条，点缩略条开视频弹窗），关闭时按形态给提示条；提示条自下而上堆叠、默认 5.2 秒、`sticky` 9 秒、右上角叉可关。
- 验收钩子：`#page-scene`、`#ps-card[data-pos][data-variant]`、`[data-act="page-back"]`、`[data-act="pa-cancel"]`、`[data-act="pa-lock"]`、`.pa-chip`、`#corner .prealert`、`#toast-stack .toast`、`#video-modal`、`#vm-card[data-max]`。

#### 08 健康锁屏（ref:DocsC 08 段；原型 1049–1142、2365–2805 行）

- store：`usePlayerStore`（`PlayerView`）。写 `player.ts` handler。
- 组件：`views/player/LockScreen.vue`、`VideoStage.vue`、`VideoReel.vue`、`VideoPicker.vue`、`TaskRail.vue`、`CompleteLayer.vue`。
- 命令（本模块实现）：`player-start`、`lock-preview`、`p-tasks-toggle`、`p-task-toggle`、`p-task-add`、`p-task-del`、`carousel-go`、`p-toggle`、`p-full`、`video-list`、`video-picker-close`、`video-picker-random`、`video-picker-pick`、`player-toggle`、`player-mute`、`player-volume`、`player-seek`、`p-seek`、`player-sound`、`player-exit`、`player-complete`。02 与 04 的「预览锁屏 / 试播」按钮都发 `player-start`（带 `preview:true` 与内容 id），`lock-preview` 是 02 的「预览锁屏」按钮专用入口，等价于 `player-start({ preview:true, reminderId:'r1' })`。
- 规则：六区布局；正式时长取 `config.duration`，预览固定 60 秒、背景图试播 45 秒；顶部显示「预览模式」标记，正式时不存在；退出按钮文字「退出 / 退出预览」，底部提示按 `config.exitMethod` 生成（五个取值见原型 2412 行文案）；两种暂停互不影响（点画面只停视频，点控制条暂停只停计时）；进度条可拖、拖到最右结束；方向键 ±5 秒、回车/空格暂停；舞台全屏进入时暂停提醒、退出只解除全屏层；完成层正式显示「已休息 mm:ss」并 15 秒自动关闭，关闭时给提示条「休息结束」，预览层不自动关闭；任务面板与今日清单同源（`also` 携带 `today` 视图），勾选连带子任务、删除先确认、添加空值不加；白噪音真播放。
- 验收钩子：`#player[data-mode]`、`#p-tip`、`#pl-body`、`#p-countdown`、`#p-remain`、`#p-preview`、`#p-stage`、`#p-video`、`#p-reel .pl-vcard`、`#pl-picker`、`#p-tasks[data-open]`、`#p-tasks-list .pl-task`、`#p-progress`、`#p-play`、`#p-mute`、`#p-sound`、`#p-exit`、`#p-complete`、`#pc-auto`。

#### 09 计划任务看板（ref:DocsC 09 段；原型 894–926、2060–2260、4271–4412 行）

- store：`useBoardStore`（`BoardView`）。写 `board.ts` handler。
- 组件：`views/board/BoardWindow.vue`、`LaneColumn.vue`、`TaskEditDialog.vue`、`LaneDialog.vue`、`GroupDialog.vue`、`MdImportDialog.vue`、`MdExportDialog.vue`。
- 命令：`board-max`、`board-lines`、`board-add-lane`、`lane-create`、`lane-del`、`lane-fold`、`lane-mode`、`lane-resize`、`lane-move`、`lane-task-add`、`todo-toggle`、`todo-edit`、`todo-delete`、`todo-level`、`task-save`、`task-delete`、`group-open`、`group-add`、`group-del`、`group-up`、`group-down`、`group-color`、`group-name`、`group-save`、`board-import`、`md-mode`、`md-import-run`、`board-export`、`export-copy`。
- 规则：工具栏从左到右为标题、完成数、「看板宽度 N px · 拖动分组右边缘调整」（改文案，修 09:346）、分组行数分段、分组管理、新增分组、导入、导出；标题栏放最大化；行数切换按 R09-04 平均分配；分组可折叠、可切换 Markdown（边打边同步）、可删除（剩一组时提示「至少保留一个分组」）、可拖动手柄换位、右边缘拖动调宽（240–600，全组共用）；快速输入回车加到本组最前；任务卡勾选连带子任务并重排、Tab 降级 / Shift+Tab 升级带整棵子树并提示「层级已调整 · 第 N 级」、铅笔与点空白开编辑弹窗、叉弹删除确认；编辑弹窗只改标题，空标题保存时提示「标题不能为空」且不关；分组管理与新增分组弹窗的配色取自 6 色常量，上移/下移用方向相反的图标；导入按 `## 分组名` 与缩进解析，支持覆盖/追加，无标题归「导入的分组」，完成后提示「N 个分组 · M 个任务」；导出文本首行 `# 计划任务`，复制成功提示「已复制到剪贴板」。
- 验收钩子：`[data-act="board-add-lane"]`、`[data-act="board-import"]`、`[data-act="board-export"]`、`[data-act="board-max"]`、`[data-act="board-lines"][data-n]`、`#lanes`、`article.lane[data-lane]`、`[data-act="lane-fold"][data-lane]`、`[data-act="lane-mode"][data-lane]`、`[data-lane-resize]`、`.task[data-task]`、`#dlg-task`、`#dlg-lane`、`#dlg-group`、`#dlg-md`、`#dlg-export`、`#dlg-confirm`。

#### 10 今日任务（ref:DocsC 10 段；原型 928–962、3179–3386、3924–4050 行）

- store：`useTodayStore`（`TodayView`）。写 `today.ts` handler。
- 组件：`views/today/TodayWindow.vue`、`TemplateAppendDialog.vue`（追加弹窗数据来自 05 的命令，界面归 10 窗口）。
- 命令（本模块实现）：`today-add`、`today-md`、`today-clear`、`todo-toggle`、`todo-edit`、`todo-delete`、`today-task-save`、`today-child`、`today-task-delete`、`today-level`。追加模板的两个命令（`tpl-append-open`、`tpl-append-ok`）由本窗口的按钮发出，实现在 05。
- 规则：顶部日期按当天生成「11 月 25 日 · 周二」样式文案；完成数「完成 N / M」；输入回车与「添加」等价，加完清空并保持焦点，≤80 字；卡片五部分（勾选圈、标题、子任务进度、编辑、删除），二三级缩进；Tab 降级 / Shift+Tab 升级 / 空格与回车勾选（修 R10-15）；详情弹窗标题自动全选，空标题提示「标题不能为空」；添加子任务后关弹窗并插入「新子任务」降一级（满三级仍三级）；删除先确认；Markdown 视图隐藏新增行、按钮变「卡片视图」，解析规则与看板一致，切回按行对应（原型行为，接受错位并在交付说明记录）；清空已完成直接移除不确认；空清单提示「今天还没有任务。从上面输入一件最重要的事开始。」。
- 验收钩子：`#win-tasks`、`#today-date`、`#today-progress`、`#today-input`、`#today-list .task[data-task="n1"]`、`[data-act="today-md"]`、`[data-act="today-clear"]`、`[data-act="tpl-append-open"]`、`#dlg-today`、`#dlg-confirm`、`#dlg-tpl-append`。

### 3.7 需求文档 5.4 的处置

原则：需求列「期望」的按期望做；期望本身写成「A 或 B」的按本表选定的一种做；需要系统能力的保持 Mock 表现并在交付报告列出。

#### 3.7.1 直接按期望实现（逐条）

| 出处 | 做法 |
|---|---|
| 01:286 收起后仍高亮 | 收起后 `win=null`，三个入口都不高亮 |
| 01:287–288 锁屏看不到暂停状态 | 锁屏顶部信息条在暂停时显示「提醒已暂停」小徽标，胶囊文案与菜单文案各自保留（06 的五态文字本来就不同） |
| 01:290 热键无效 | 页面内 `keydown` 实现四组热键（board/task 开窗、lock 进锁屏、pause 切换），锁屏内只响应 lock 热键 |
| 01:291 时段内恢复后文字错 | 恢复后显示「运行中」，并记录本时段不再自动暂停 |
| 02:313 默认页签 | 默认「常规」 |
| 02:314 应用不变灰 | 无改动时「应用」「保存」都禁用并变灰 |
| 02:316 重置保留范围 | 重置恢复设置/提醒/模板，保留看板、今日、内容库标题；确认框文案写明 |
| 02:321 时段填不完整静默回退 | 不静默改值，提示「请填完整的暂停时段」 |
| 03:301 上下限仅失焦纠正 | 保留失焦夹取，并在提示文字里写明范围（不新增校验弹窗） |
| 03:302 仅剩一条垃圾桶可点 | 禁用并提示「至少保留一条提醒」 |
| 03:303 保存后重新计时 | 保存后重算所有 `nextFireAt` |
| 03:305 出现「每 0.75 小时」 | 单位换算后按当前单位整除显示，余数回落分钟 |
| 05:262 新增条目无 id | 所有条目一律带 id，勾选/编辑/删除三键可用 |
| 05:263 追加弹窗勾选与计数不一致 | 以条目 id 去重，计数与勾选同步 |
| 05:266 编辑弹窗自动全选 | 保留全选（原型行为），不额外改动 |
| 07:298 剩余时间不同步 | `{remaining}` 与倒计时同时刷新 |
| 08:386 预览条被压住 | 播放器改为 `grid` 三段（顶栏 / 主体 / 底栏），主体 `min-height: 0`，900 高下预览条与控制条各占位 |
| 08:389 面板勾父不连带子 | 走同一套任务树算法 |
| 08:389 面板删除无确认 | 面板删除也走确认框，文案「删除待办」 |
| 08:385 背景图模式全屏提示走不到 | 背景图模式不显示全屏按钮，也不保留提示 |
| 08:384 白噪音无声 | WebAudio 真播放 |
| 09:309 行数不平均 | 按 R09-04 平均分配 |
| 09:344 编辑弹窗空标题无提示 | 提示「标题不能为空」且不关闭 |
| 09:346 宽度提示文案 | 改为「拖动分组右边缘调整」 |
| 09:347 分组管理删除提示 | 提示与结果对齐：立即生效，文案改为「已删除分组」 |
| 09:348 上移/下移同图标 | 换成方向相反的图标 |
| 09:349 折叠/切写法/调层级不计改动 | 看板整体不计未保存（见 3.3.4 第 3 条），此条差异在交付报告写明 |
| 10:240 日期写死 | 按当天日期与星期生成 |
| 10:241–242 Tab/空格/回车无效 | 三种键生效：Tab 降级、Shift+Tab 升级、空格与回车勾选 |
| 10:245 窗口与面板删除文案不一致 | 统一为确认框「删除待办」 |
| 04:221 背景图卡片重复「背景图」 | 只保留标题下的一处 |
| 04:222 删除背景图文案仍写视频 | 删除确认文案按类型替换 |
| 07:293 缩略条永不显示 | 角落弹窗卡显示视频缩略条，点开视频弹窗 |
| 07:296 提示条无预览入口 | 不新增按钮（02、07 的 5.1 按钮表都没有这一行），提示条由真实操作产生：暂停/恢复、稍后、取消锁屏、休息结束、保存/应用/取消/重置/导入、导入内容、绑定视频、层级调整、复制导出 |

#### 3.7.2 二选一的选定

| 出处 | 选择与理由 |
|---|---|
| 03:265 类型不可改 vs 03:304 允许改类型 | 取 5.2 规则 R03-03「新增时定死」；新增按钮已用「新增锁屏提醒 / 新增弹窗提醒」两个文案说明，不再加提示 |
| 05:236/264 模板改动要点亮未保存 vs 02:280 取消范围 | 取 02:280：模板即时生效，不计脏标记，不参与保存/取消 |
| 09:320 看板改动计入未保存 vs 02:280 | 同上：看板即时生效，不计脏标记，取消只还原分组行数 |
| 04:219–220 内容库改动参与保存 vs 04:199 即时生效 | 取 R04-12：内容库全部即时生效，不计脏标记 |
| 02:315 取消是否还原模板/内容库/看板 | 不还原，与 02:280 的范围一致 |
| 05:259 工具栏写 Tab 调层级实际无效 | 让 Tab 真正生效（与 10 一致） |
| 10:243 详情弹窗无优先级/截止/标签 | 不提供这些字段的编辑，数据结构保留在 Mock 里；09:341 同理 |
| 09:340 卡片不能拖动 | 不实现任务拖动，保留 Tab/Shift+Tab 与勾选排序；交付报告写明 |
| 10:244 Markdown 切回按行对应会错位 | 保留按行对应，接受错位并写明 |
| 08:383 只有 v1 有视频文件 | Mock 只给 v1 真实 mp4，其余按封面计时模拟；全屏按钮仅对有文件的视频显示 |
| 08:387 托盘/页面预览进入后光标回不到原位 | 属系统能力，Mock 不做 |
| 07:295 角落卡无线下入口 | 到点自动出现（Mock 调度）+ `window.__jjMock.showCornerCard(id)` 供验证；页面预览菜单保持三项（R01-14） |
| 07:297 只能手动预览 | Mock 调度真实到点触发 |
| 06:255 错过提醒 | 跳过不补（R06-16 语义），最多在启动重算时按当前时刻排下一次 |
| 06:259 取消锁屏无重算 | 取消后从当下按原规则重算 |
| 06:260 稍后到点遇暂停 | 丢弃不补（R06-13） |
| 06:261 系统锁屏 | 不实现，设置里不新增选项（02 按钮表无此项），交付报告写明 |
| 06:262 提示条被锁屏遮住 | 锁屏内用顶部徽标显示暂停状态；提示条层级提高到锁屏之上（`z-index` 高于 `#player`） |

#### 3.7.3 系统能力替换表

| 需求里的系统能力 | Mock 阶段做法 |
|---|---|
| 原生托盘图标与右键菜单 | 任务栏右侧的托盘按钮 + 向上弹出的菜单（原型同） |
| 全局热键 | 页面内 `keydown`；窗口未聚焦时不生效，交付报告写明 |
| 最小化到托盘 | 收起三个窗口并提示；不隐藏窗口 |
| 真实进程退出/重启 | `appQuit` 状态 + 退出卡片；`restart-app` 复位状态 |
| 文件选择（导入视频/背景、更换内容目录） | 演示导入 + 提示条；路径只显示 |
| 真实文件读取（导入配置） | 内置示例配置逐项覆盖 |
| 系统锁屏 | 不支持，见 3.7.2 |
| 开机自启 | 只保存开关取值 |
| 托盘图标单色 | 只保存取值，图标不换色（原型同样无变化） |
| 按时间自动到点 | Mock 调度器在页面内每秒判定 |
| 剪贴板 | `navigator.clipboard.writeText`；失败时提示「请手动复制（Ctrl+C）」并全选文本 |
| 多窗口/多屏定位 | 单窗口；弹窗位置用绝对定位换算到窗口四角 |

### 3.8 验证工具（`tools/ui-check/`）

1. `lib.ts`：`startPage(url = 'http://localhost:1420')` 复用 `docs/模块需求/_tools/cdp.ts` 的 `openPage()`，默认 1440×900、dpr 1；随后用 `page.eval("location.href = '<url>'")` 导航，并忽略该次调用的异常（导航会销毁执行上下文），再以 `exists('#dock')` 轮询就绪，最多 10 秒。其余方法：`click(sel)`、`fill(sel,text)`、`key(key,shift?)`、`hover(sel)`、`wait(ms)`、`crop(sel,pad?)`、`shot(path,clip?)`、`text(sel)`、`count(sel)`、`attr(sel,name)`、`exists(sel)`、`assert(cond,msg)`、`similarity(pngA,pngB)`（把两张 PNG 以 data URI 放进同一页面用 canvas 缩到 32×32 灰度算平均绝对差，返回 0–1）。`regress.ts` 与 `cases.ts` 都接受 `--url` 覆盖地址，脚本不负责启动 dev server（运行前提写进 `tools/ui-check/README.md`）。
2. `regress.ts`：导入 `docs/模块需求/_tools/shots/*.ts` 的 107 个 `Shot`，逐个执行：
   - 通用前置：点 `[data-tab="reminders"]`（原型默认停在提醒管理，本实现默认常规）。
   - `click`/`rclick`/`dblclick`/`hover`/`fill`/`focus`/`key`/`scroll`/`wait`/`crop` 原样执行；`marks` 一律跳过（不画编号圆号）；`js` 步骤按 `overrides.ts` 替换，未登记的直接报错。
   - 截图写到 `tools/ui-check/out/<模块>-<短名>.png`，与 `docs/模块需求/images/<模块>-<短名>.png` 比对相似度。
   - `baseline.json` 不存在时写入本次分数并打印「已记录 N 张基线」；存在时逐张比较，低于基线 0.03 或低于 0.85 的标 FAIL；`accepted-deltas.md` 里登记过的短名只报 WARN。
   - 退出码：有 FAIL 为 1。
3. `overrides.ts`：登记 10 处脚本替换，内容固定：
   - `01/tray-reminding`：`showPrealert(REMINDERS[1])` → `window.__jjMock.showCornerCard('r2')`
   - `07/prelock-urgent`：`REMINDERS[0].advance = "6"` → `window.__jjMock.setAdvance('r1', 6)`
   - `07/prelock-center`：`S.vals.position = "center"` → `window.__jjMock.setPosition('center')`
   - `07/corner-prealert`：`showPrealert(REMINDERS[0])` → `window.__jjMock.showCornerCard('r1')`
   - `07/corner-popup`：`showPrealert(REMINDERS[1])` → `window.__jjMock.showCornerCard('r2')`
   - `07/video-modal`、`07/video-modal-max`：`openVideoModal(LIB.items[0])` → `window.__jjMock.openVideoModal('v1')`
   - `07/toasts`、`07/snooze-toast`：`toast({...})` → `window.__jjMock.toast({...})`（参数原样）
   - `10/empty`：`TODAY.items.length = 0; renderToday();` → `window.__jjMock.clearToday()`
   - 纯装饰脚本（08 的 `.pl-stage-meta` 偏移、08 与 09 的按钮文字包层、09 的 `#lanes` 内边距、10 的输入框内边距与 `.subprog` 高度）→ 替换为空操作，原因写在 `overrides.ts` 注释里。
4. `cases.ts` + `cases/NN.ts`：每个模块导出 `{ name, steps }`，steps 直接调命令并断言视图与 DOM。覆盖需求文档第 6 节检查清单里可在前端验证的条目，外加 3.3.4 的每条 Mock 规则至少一条断言。运行方式同 regress，输出 `PASS/FAIL` 计数。

### 3.9 文档与截图审核

交付前对以下界面各留一张截图到 `.screenshots/<时间戳>/`：设置中心常规页、提醒管理页、视频管理页、模板页、看板（含导入弹窗）、今日任务（含详情弹窗）、角落预提醒卡、角落弹窗卡、视频弹窗、健康锁屏（正式）、健康锁屏（预览完成层）、深色配色下的设置中心。逐张核对对齐、间距、溢出、文案。

### 3.10 编码规范

项目没有 ESLint/Prettier 配置，按 Google TypeScript Style + JSDoc/TSDoc 执行，并遵守 `AGENTS.md` 4.1–4.4。本计划补充的可检查项：

1. 标识符只用 ASCII；注释用中文写业务意图；导出的函数、类型、组件 props 必须有文档注释。
2. 单函数 ≤80 行，单组件文件 ≤300 行（超过即拆子组件）；嵌套 ≤3 层。
3. 禁止 `any`；需要放宽时用 `unknown` 再收窄。禁止非空断言 `!`（除 DOM 查询后紧跟的存在性判断）。
4. 异常必须具体捕获并带原因；禁止空 `catch {}`。通道调用统一 10 秒超时。
5. 所有新增文件 UTF-8、LF、无 BOM、无零宽字符与 NBSP；落盘后用 `bun check` 与一次 `grep -P "\r|[\x{200B}-\x{200D}\x{FEFF}]"` 抽查。
6. 视图里不出现 `callCommand` 的业务判断：需要的文字、计数、可用性都由视图数据给出（如 `canAppend`、`canDeleteSelected`、`scheduleText`）。
7. 组件不读 `window.__jjMock`；只有 `tools/` 与 `src/mock/debug.ts` 可以使用。
8. `console` 只允许出现在 `src/mock/`（命令未实现、损坏数据告警）与 `tools/`，界面代码不许打印。

## 4. 任务分解（WBS）

总任务点 101：A 基座 45、B 模块 46、C 收口 10。

```mermaid
flowchart TD
  A1["A.1 类型"] --> A2["A.2 常量与命令表"]
  A2 --> A3["A.3 通道"]
  A5["A.5 Mock 基座"] --> A4["A.4 种子"]
  A5 --> A6["A.6 任务树算法"]
  A5 --> A7["A.7 调度核心"]
  A4 --> A8["A.8 handler 汇总"]
  A6 --> A8
  A7 --> A8
  A3 --> A12["A.12 外壳与 store 骨架"]
  A13["A.13 共享组件"] --> A12
  A9["A.9 样式组1"] --> A15["A.15 配置改造"]
  A10["A.10 样式组2"] --> A15
  A11["A.11 样式组3"] --> A15
  A12 --> A15
  A15 --> A14["A.14 验证工具"]
  A14 --> B["B.1–B.10 十个模块"]
  B --> C["C.1–C.5 收口"]
```

### A 阶段：基座（45 点）

**任务 A.1：类型定义（2 点）**
- File：`src/api/types.ts`
- Agent：coder。Depends：无。Parallel：与 A.9–A.11、A.14 可并行。
- 输入：3.3.1 的类型清单。输出：可 `vue-tsc` 通过的类型文件。
- 关键步骤：逐字落盘 3.3.1 的类型；`TaskView.children` 用 `{done,total}|null`；每个 interface 上方一段中文注释说明用途。
- 验收：`bun check` 无错；文件里没有 `any`。

**任务 A.2：常量与命令表（3 点）**
- File：`src/api/contract.ts`
- Agent：coder。Depends：A.1。Parallel：与 A.5、A.9–A.11 并行。
- 输入：3.3.1 的常量段 + 3.6 各模块命令清单。输出：`COMMAND_GROUPS`（11 组、全部命令 id 列全）与 3.3.1 的全部常量。
- 关键步骤：按 3.6 把每个模块的命令名逐个敲进对应组；`COMMAND_GROUPS` 写成 `as const`；导出 `ALL_COMMANDS: readonly string[]`（扁平化）。
- 验收：`ALL_COMMANDS` 数量与 3.6 列出的总数一致（把数字写进一个单测式断言 `bun -e` 或 cases 里核对）；`bun check` 通过。

**任务 A.3：命令与事件通道（2 点）**
- File：`src/api/commands.ts`、`src/api/events.ts`
- Agent：coder。Depends：A.1、A.2。Parallel：与 A.5 并行。
- Change：`commands.ts` 导出 `setCommandTransport(fn)`、`callCommand<T>(name, args?)`、`COMMAND_TIMEOUT_MS = 10_000`；默认传输 `invoke`；调用超时后用 `Promise.race` 抛 `{ok:false,message:'命令超时'}`。`events.ts` 导出 `setEventSource(fn)`、`onEvent<T>(name, cb)`、`Unsubscribe`、`EVENT_NAMES`（3.3.3 的 11 个）。
- 约束：`invoke(` 只出现在本文件；`listen(` 只出现在本文件。旧文件里的 `ping*` 与 `onSettingsChanged` 等一次性删掉，调用方在 A.12 的 store 骨架里改用 `callCommand`。
- 验收：`grep -n "invoke(\|listen(" src --include=*.ts --include=*.vue` 只命中这两个文件；`bun check` 通过。

**任务 A.4：种子数据（2 点）**
- File：`src/mock/seed.ts`
- Agent：coder。Depends：A.1。Parallel：与 A.6、A.7、A.9–A.11 并行。
- 输入：原型 1348–1461 行。输出：`createSeedState()` 返回完整 `MockState` 初值。
- 关键步骤：逐条抄 r1–r5（含 `preBody`/`body`/`popupHold`/`contentVideo`/`contentBg`/`advance`）、v1–v5（只有 v1 有 `src: '/assets/video/stretch-6297106.mp4'`）、b1–b5、l1–l4（l4 `folded:true`、颜色按原型）、t1–t10、n1–n4、tp1–tp3；`AppConfig` 取原型默认值，其中 `duration:20`、`volume:60`、`cueVolume:60`、`snooze:[1,3,5,10,15]`、`position:'bottomRight'`、`themeMode:'light'`、`exitMethod:'button'`（测试用例 02:108 要求默认「点击退出」，原型写 `doubleClick`，按需求取 `button`）、`boardLines:2`、四组热键。
- 验收：`seed.ts` 里 r1 的 `times` 为 `['12:30']`、`advance` 为 300；l4 `folded === true`；v1 `src` 非空且其余为空。

**任务 A.5：Mock 基座（3 点）**
- File：`src/mock/state.ts`、`src/mock/context.ts`、`src/mock/emitter.ts`、`src/mock/index.ts`、`src/mock/debug.ts`
- Agent：coder。Depends：A.1、A.3。Parallel：与 A.9–A.11 并行。
- Change：`state.ts` 导出 `MockState`（沿用 `createSeedState()` 的结构，含 `configSaved/configDraft/configApplied`、`reminders/remindersSaved`、`board`、`today`、`templates`、`library`、`shell`、`player`、`page`、`corner`、`toasts`、`scheduler`）与单例 `state`；`emitter.ts` 实现 `emit(name,payload)`/`on(name,cb)`；`context.ts` 导出 `Ctx`（`state`、`emit`、`toast(cfg)`、`fail(msg)`、`nowMins()`、`id(prefix)`）；`index.ts` 的 `installMock()` 注入传输与事件源、`setInterval` 起调度与时段检查、挂 `window.__jjMock`；`debug.ts` 实现 3.3.4 第 14 条的接口。
- 约束：`installMock()` 只在 `import.meta.env.VITE_USE_MOCK !== 'false'` 时调用；`debug.ts` 不在界面代码里被 import。
- 验收：`bun run dev` 后控制台执行 `window.__jjMock.state.configSaved.duration` 返回 20；`window.__jjMock.seed()` 重置后提醒条数回到 5。

**任务 A.6：任务树算法（2 点）**
- File：`src/mock/ops/task-ops.ts`、`src/mock/ops/markdown.ts`
- Agent：coder。Depends：A.1。Parallel：与 A.4、A.7 并行。
- Change：`toggle(items,id)`、`setLevel(items,id,delta)`、`remove(items,id)`、`addChild(items,id,title)`、`add(items,title)`、`levelOf(items,id)`、`stats(items,id)`、`parseMarkdown(text)`、`toMarkdown(items)`、`toBoardMarkdown(lanes)`、`parseBoardMarkdown(text)`。
- 规则：完成项移到同级未完成项之后；层级 1–3；删父连带子树；`parseMarkdown` 识别 `- `、`- [ ]`、`- [x]`、`* `、缩进两格降一级、`---` 忽略。
- 验收：在 `tools/ui-check/cases/` 之前先用 `bun -e` 或临时脚本跑：`toggle` n1 后其子项全部 `done=true`；`setLevel` 到 4 被夹回 3；`parseMarkdown('## A\n- [x] x\n  - y')` 得到 1 个分组、2 条任务且第二条 level 2。临时脚本用完删除。

**任务 A.7：调度核心（4 点）**
- File：`src/mock/scheduler.ts`、`src/mock/hotkeys.ts`、`src/mock/media.ts`
- Agent：coder。Depends：A.4、A.5。Parallel：与 A.6、A.9–A.11 并行。
- Change：`scheduler.ts` 实现暂停机（3.3.4 第 5、6 条）、`nextFireAt` 计算、`tick()`、`pauseAll/resumeAll/pauseFromUser/resumeFromUser/inPauseWindow/suppressedWindow`、状态文字拼装（`pauseStatusText`/`pillText`/`menuPauseText`/`dotState`）、`ensureNextFires()`（保存或改动后重算）、`snooze(id,minutes)`、`cancelLock(id)`、内容挑选 `pickContent(rem)`。`hotkeys.ts` 实现页面内四组热键匹配与分发。`media.ts` 实现 `playCue('start'|'end')` 与 `startWhiteNoise()/stopWhiteNoise()/setVolume()`。
- 验收：调 `window.__jjMock.state.reminders[1].gap=5`、`window.__jjMock.tick()` 后 3 秒内在角落出现提醒；点暂停后 `tick()` 不出现；`pauseStatusText` 依次为「运行中 → 已暂停 → 运行中」。

**任务 A.8：handler 汇总（1 点）**
- File：`src/mock/handlers/index.ts`
- Agent：coder。Depends：A.3、A.6。
- Change：用 `import.meta.glob('./*.ts', { eager: true })` 收集各模块 handler，校验键集合 ⊆ `ALL_COMMANDS` 且运行期缺失命令时报错；导出 `handle(name,args)`。
- 注意：`handlers/` 目录下只放十个模块的 handler，算法放进 `mock/ops/`，避免被 glob 收进来。
- 验收：A 阶段结束时 handler 只有 shell 一个也能跑（其余命令返回 `{ok:false,message:'命令未实现'}` 并打日志），不崩。

**任务 A.9：样式组 1（3 点）**
- File：`src/styles/od-layout.css`、`theme.css`、`dock.css`、`controls.css`
- Agent：coder。Depends：无。Parallel：与 A.10、A.11、A.4、A.6 并行。
- Change：按 3.4.1 的行号区间整段抄原型 CSS；`theme.css` 保留原型 `:root` 与 `body[data-theme="dark"]` 变量（替换现有骨架的 `--jj-*` 变量，全局改名由 A.15 同步）。
- 验收：四个文件的选择器并集覆盖原型 8–231 行的全部选择器（用 `grep -c` 抽查 `.dock-app`、`.btn-primary`、`.set-row`、`.od-tray` 等）；`bun run dev` 时任务栏与按钮有样式。

**任务 A.10：样式组 2（3 点）**
- File：`src/styles/settings.css`、`board.css`、`library.css`、`reminders.css`、`today.css`、`dialogs.css`、`tray-menu.css`、`quit-card.css`
- Agent：coder。Depends：无。Parallel：与 A.9、A.11 并行。
- Change：按 3.4.1 抄 232–333、334–383、532–569、582–659 行。
- 验收：`grep` 抽查 `.set-nav`、`.lane-head`、`.cc-media`、`.rem-item`、`.snooze-cell`、`.tm-item`、`.quit-card` 均存在。

**任务 A.11：样式组 3 与 Element Plus 覆写（3 点）**
- File：`src/styles/corner.css`、`page.css`、`player.css`、`player-v2.css`、`prealert-v2.css`、`board-lines.css`、`windows.css`、`src/styles/element-overrides.scss`
- Agent：coder。Depends：无。Parallel：与 A.9、A.10 并行。
- Change：抄 384–531、570–581、660–859 行；`windows.css` 按 3.4.1 写三个窗口尺寸与 `.stage` 居中；`element-overrides.scss` 按 3.4.1 的四条写。
- 验收：`bun run dev` 后 `<html>` 上有 `.el-*` 变量生效（`getComputedStyle(document.documentElement).getPropertyValue('--el-color-primary')` 等于 `#07C160`）。

**任务 A.12：外壳与 store 骨架（5 点）**
- File：`src/App.vue`、`src/layouts/DockBar.vue`、`src/layouts/BlankLayout.vue`、`src/components/WinFrame.vue`、`src/views/shell/{TrayMenu,DockPreviewMenu,QuitCard}.vue`（占位版）、`src/views/settings/SettingsWindow.vue`（占位版）、`src/views/board/BoardWindow.vue`（占位版）、`src/views/today/TodayWindow.vue`（占位版）、`src/stores/use{Shell,Settings,Reminders,Library,Templates,Scheduler,Player,Board,Today,Toast}Store.ts`、`src/stores/start.ts`
- Agent：coder。Depends：A.1、A.3、A.5、A.13。
- Change：按 3.5 落盘外壳结构与 `startStores()`；DockBar 写出任务栏完整静态结构（品牌、三个入口、页面预览按钮、暂停胶囊、时钟、托盘按钮）与三个窗口的 `v-show` 容器；每个 store 写成「`state` + `load()` + `dispatch<N>(name,args)` + `onEvent()`」四段骨架，`load()` 调 `callCommand('<模块>.get')`（`shell.get`、`settings.get`……），`dispatch` 用 `callCommand` 并把返回值整体赋值，`onEvent` 订阅本域事件。
- 验收：`bun run dev` 后页面出现任务栏与空窗口；控制台无未捕获错误；`bun check` 通过；六个占位组件各渲染 `.win` 外壳。

**任务 A.13：共享组件与 composable（5 点）**
- File：`src/components/AppIcon.vue`、`src/components/icons.ts`、`src/components/TaskTree.vue`、`src/components/MdEditor.vue`、`src/components/ConfirmDialog.vue`、`src/components/TaskDetailDialog.vue`、`src/composables/useTheme.ts`、`useClock.ts`、`useDialogs.ts`、`useConfirm.ts`、`useEscapeStack.ts`
- Agent：coder。Depends：A.1。
- Change：`icons.ts` 抄原型 1316–1341 的 `ICONS`；`AppIcon` 接 `name`、`size`、`strokeWidth`，生成与原相同的 `<svg class="od-icon" style="--od-icon-size:Npx">`；`TaskTree` 按原型 `todoRowHtml` 的结构输出 `.task`、`.check`、`.task-title`、`.subprog`、`.task-more`、`.task-del` 并发出 `toggle/edit/delete/level` 事件；`MdEditor` 是 `textarea.md-editor` + 提示行；`ConfirmDialog` 渲染 `#dlg-confirm` 并暴露 `confirm(title, body, okLabel, danger)` 的 Promise 接口；`TaskDetailDialog` 渲染 `#dlg-today`；composable 按 3.2 第 8 条实现 Esc 栈、主题、时钟（30 秒）、弹窗登记。
- 验收：`ConfirmDialog` 单测式用例：调 `confirm()` 后 DOM 出现 `#dlg-confirm[open]`，点 `[data-act="confirm-yes"]` Promise 解析为 true，点 `confirm-no` 为 false。

**任务 A.14：验证工具（4 点）**
- File：`tools/ui-check/lib.ts`、`regress.ts`、`cases.ts`、`overrides.ts`、`tools/ui-check/accepted-deltas.md`
- Agent：coder。Depends：A.12、A.15。
- Change：按 3.8 实现；`regress.ts` 从 `docs/模块需求/_tools/shots/NN.ts` 动态导入 `defineShots` 产物，复用 `docs/模块需求/_tools/cdp.ts` 的 `openPage`。不加入主 `tsconfig.json`（避免把 `docs/**/_tools/*.ts` 拉进 `vue-tsc`），在 `tools/ui-check/README.md` 写一句「bun 直接运行，不做 tsc 检查」。
- 验收：`bun run ui:regress --only 00` 能跑完 5 张、打印相似度、写出 `out/00-shell.png` 与 `baseline.json`；`bun run ui:cases` 在只有 A 阶段代码时输出 0 条用例并通过（退出码 0）。

**任务 A.15：配置改造与素材（3 点）**
- File：`src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json`、`index.html`、`package.json`、`tsconfig.json`、`vite.config.ts`、`src/main.ts`、`public/assets/**`，删除 `src/router/`、`src/config/app.ts`、旧的 8 个 store 与占位视图、`public/tauri.svg`
- Agent：coder。Depends：A.9–A.12。
- Change：按 3.3.5 六条执行；素材复制用 `cp`；删除文件前先确认 `grep -rn "router\|ModulePlaceholder\|config/app" src` 的命中清单，逐个改掉再删。
- 验收：`bun install`（新增 sass-embedded、移除 vue-router）、`bun check`、`bun run build`、`cd src-tauri && cargo check` 四条全通过；`bun run dev` 打开后无 404（`/assets/stock/plant.jpg` 返回 200）。

### B 阶段：模块（46 点）

每个 B 任务的固定交付物：本模块 store 填充、views 组件、`src/mock/handlers/<模块>.ts`、`src/styles/modules/NN-*.css`（需要覆盖时）、`tools/ui-check/cases/NN.ts`。共同验收：`bun check` 通过；`bun run ui:cases --only NN` 全绿；`bun run ui:regress --only NN` 无 FAIL（或差异已登记）。

**任务 B.1：01 托盘、任务栏与窗口（4 点）** — File：`stores/useShellStore.ts`、`mock/handlers/shell.ts`、`views/shell/{TrayMenu,DockPreviewMenu,QuitCard}.vue`、`styles/modules/01-shell.css`、`tools/ui-check/cases/01.ts`。Depends：A 全部。Parallel：与 B.2–B.10 并行（文件不重叠；DockBar 在 A.12 已定稿，本任务不改它）。
- 关键步骤：shell handler 实现 3.6/01 的 13 条命令；圆点四态、暂停文字、页面预览三项、托盘菜单六项、退出与重启；热键由 A.7 的 `hotkeys.ts` 调用本 handler 的 `open-window`/`pause-toggle`/`player-start`。
- 验收：`cases/01.ts` 覆盖「三入口互斥」「关闭后不高亮」「退出后只剩卡片」「重启回设置中心」「胶囊点击恢复」五条；regress 的 01 组 5 张无 FAIL。

**任务 B.2：02 设置中心（6 点）** — File：`stores/useSettingsStore.ts`、`mock/handlers/settings.ts`、`views/settings/{SettingsWindow,TabGeneral,TabLock,TabData}.vue`、`styles/modules/02-settings.css`、`cases/02.ts`。Depends：B.1（shell 提供窗口与提示条）、B.3（提醒页签挂载点）。
- 关键步骤：`SettingsWindow` 负责 `.set-layout`、`#set-nav`（7 项 + 底部今日任务入口）、`#set-scroll` 内按 `settingsTab` 渲染四个自有页签与三个外部页签组件（03/04/05）、`.set-actions` 三按钮与 `#dirty`；`TabGeneral`/`TabLock`/`TabData` 用 Element Plus 控件重建 3.4.3 第 1 条；`settings.ts` 实现 3.6/02 的命令与三份设置状态语义。
- 验收：默认页签为常规；无改动时两个按钮 `disabled`；改一个开关 → 黄点出现、按钮可点；点应用 → 黄点仍在；点取消 → 值回滚且黄点消失；点保存 → 黄点消失且 `configSaved` 更新。这些逐条写进 `cases/02.ts`。

**任务 B.3：03 提醒管理（4 点）** — File：`stores/useRemindersStore.ts`、`mock/handlers/reminders.ts`、`views/settings/{TabReminders,ReminderList,ReminderEditor}.vue`、`styles/modules/03-reminders.css`、`cases/03.ts`。Depends：B.2（页签容器）。
- 验收：新增锁屏/弹窗提醒的默认值与提示条；删除确认与「至少保留一条」；间隔夹取 5–180；标题 48 字计数；时间组增删；类型不提供切换；预览打开对应页面且标注未保存。

**任务 B.4：04 内容库（4 点）** — File：`stores/useLibraryStore.ts`、`mock/handlers/library.ts`、`views/settings/{TabVideo,TabBackground,LibraryPanel,LibraryDetail}.vue`、`styles/modules/04-library.css`、`cases/04.ts`。Depends：B.2、B.8（试播进锁屏）。
- 验收：两页签独立搜索与清空；卡片「锁屏」角标随绑定转移；删除默认视频后自动改绑第一条；删空显示「未指定」；试播以预览模式进锁屏并在退出后回到原选中项。

**任务 B.5：05 今日任务模板（4 点）** — File：`stores/useTemplatesStore.ts`、`mock/handlers/templates.ts`、`views/settings/{TabTodayTpl,TemplateList,TemplateEditor}.vue`、`styles/modules/05-templates.css`、`cases/05.ts`。Depends：B.2、B.10（今日视图与追加弹窗）。
- 验收：新增模板的两条默认内容；用今天清单生成的名称与条目；Markdown 双向同步；追加弹窗的「今日已有」禁用与计数；追加结果提示与今日清单变化。

**任务 B.6：06 提醒调度（3 点）** — File：`mock/handlers/scheduler.ts`（命令 `scheduler-tick`）、`cases/06.ts`。Depends：A.7。
- 关键步骤：把 A.7 的调度算法接到 handler 与事件上（到点 → 角落卡 / 预提醒 / 锁屏），实现 `scheduler-tick` 便于测试。
- 验收：`cases/06.ts` 六条：间隔触发、定时多组、关闭的提醒不触发、提前>0 先预提醒、提前=0 直接锁屏、暂停期间不触发。

**任务 B.7：07 提醒页面与提示条（5 点）** — File：`stores/{useSchedulerStore,useToastStore}.ts`、`mock/handlers/pages.ts`、`views/pages/{PageScene,PopupPage,PrelockPage}.vue`、`views/corner/{CornerLayer,CornerCard,ToastStack,VideoModal}.vue`、`styles/modules/07-pages.css`、`cases/07.ts`。Depends：B.6、B.2（位置设置）。
- 验收：五种关闭路径；自动收起按 `popupHold`；倒计时 ≤5 秒变色并归零进锁屏；`{remaining}` 同步；角落卡单张；缩略条打开视频弹窗；提示条堆叠与两个时限。

**任务 B.8：08 健康锁屏（6 点）** — File：`stores/usePlayerStore.ts`、`mock/handlers/player.ts`、`views/player/{LockScreen,VideoStage,VideoReel,VideoPicker,TaskRail,CompleteLayer}.vue`、`styles/modules/08-player.css`、`cases/08.ts`。Depends：A.6、B.10（任务面板同源）、B.2（时长与退出方式）。
- 验收：正式 20 分钟与预览 60 秒的差异；两种暂停互不影响；进度条拖到最右结束；Esc 先退全屏；完成层 15 秒自动关并给提示条；面板勾选写回今日窗口。

**任务 B.9：09 计划任务看板（6 点）** — File：`stores/useBoardStore.ts`、`mock/handlers/board.ts`、`views/board/{BoardWindow,LaneColumn,TaskEditDialog,LaneDialog,GroupDialog,MdImportDialog,MdExportDialog}.vue`、`styles/modules/09-board.css`、`cases/09.ts`。Depends：A.6、B.2。
- 验收：行数 1/2/3 平均分配；分组折叠/切写法/删除/拖动换位/调宽 240–600；Tab 与 Shift+Tab 带子树并提示；导入覆盖与追加、导出复制；完成数随勾选变化。

**任务 B.10：10 今日任务（4 点）** — File：`stores/useTodayStore.ts`、`mock/handlers/today.ts`、`views/today/{TodayWindow,TemplateAppendDialog}.vue`、`styles/modules/10-today.css`、`cases/10.ts`。Depends：A.6、B.2。
- 验收：日期按当天；回车与添加等价；Tab/Shift+Tab/空格/回车生效；详情空标题拦截；添加子任务降级；清空已完成不确认；Markdown 切换；追加模板入口。

### C 阶段：收口（10 点）

**任务 C.1：全量回归（2 点）** — Command：`bun run ui:regress`。Agent：task（主代理判读）。Depends：B 全部。输出：107 张的相似度表；`accepted-deltas.md` 补齐（Element Plus 控件导致差异的短名逐条写理由）。
- 验收：无 FAIL；记录每张分数与最低的 5 张。

**任务 C.2：用例全绿（2 点）** — Command：`bun run ui:cases`。Depends：C.1。输出：通过数与失败清单；失败逐条修（只修实现，不改断言口径）。
- 验收：全部 PASS，退出码 0。

**任务 C.3：代码与架构评审（2 点）** — Agent：reviewer（只读）。范围：`src/**`、`src/mock/**`、`tools/ui-check/**`。
- 检查项：业务判断是否漏到 views/stores；`invoke`/`listen` 是否只在两个通道文件；定时器是否只在 mock 与两处显示；类型是否有 `any`；组件是否超过 300 行；注释是否中文且不复述语法。
- 验收：高严重度 0；中低严重度逐条处理或写明不改理由。

**任务 C.4：截图审核（2 点）** — Command：`bun run dev` + CDP 截图到 `.screenshots/<时间戳>/`。Depends：C.1。
- 验收：3.9 列的 12 张齐全并逐张核对（对齐、间距、溢出、交互态、文案）；发现问题当场修后再拍。

**任务 C.5：冒烟与交付（2 点）** — Command：`bun check`、`bun run build`、`cd src-tauri && cargo check`、`bun run tauri dev`。Depends：C.2–C.4。
- 验收：四条命令的输出贴进交付报告；`tauri dev` 打开单窗口并显示设置中心；清理 `tools/ui-check/out/`、临时目录与本次创建的临时文件；报告写明 3.7 的偏离项、系统能力缺口、运行/预览/验证命令。

## 5. 依赖关系

| 任务 | 依赖 | 原因 |
|---|---|---|
| A.2 | A.1 | 命令表引用类型 |
| A.3 | A.1、A.2 | 通道签名与命令名 |
| A.4 | A.1 | 种子是类型实例 |
| A.5 | A.1、A.3 | inject 传输与事件 |
| A.6 | A.1 | 任务类型 |
| A.7 | A.4、A.5 | 需要状态与事件 |
| A.8 | A.3、A.6 | 校验键集合 |
| A.12 | A.1、A.3、A.5、A.13 | 外壳依赖 store 骨架与共享组件 |
| A.13 | A.1 | 组件 props 用类型 |
| A.14 | A.12、A.15 | 需要能跑的页面 |
| A.15 | A.9–A.12 | 样式与外壳就位后再切换入口 |
| B.1 | A 全部 | 外壳命令 |
| B.2 | B.1 | 窗口壳与操作栏；本任务先建 `TabReminders`/`TabVideo`/`TabBackground`/`TabTodayTpl` 四个空壳组件供页签挂载，随后由 B.3/B.4/B.5 各自重写 |
| B.3 | B.2 | 页签容器与空壳组件 |
| B.4 | B.2、B.8 | 容器与试播 |
| B.5 | B.2、B.10 | 容器与今日数据 |
| B.6 | A.7 | 调度核心 |
| B.7 | B.6、B.2 | 到点与位置 |
| B.8 | A.6、B.10、B.2 | 任务面板与设置 |
| B.9 | A.6、B.2 | 任务算法与容器 |
| B.10 | A.6、B.2 | 同上 |
| C.1–C.5 | 全部 B | 收口 |

并行清单：

- A 阶段第一批：A.1、A.9、A.10、A.11（互不依赖）。
- 第二批：A.2、A.4、A.6、A.13。
- 第三批：A.3、A.5、A.7。
- 第四批：A.8、A.12。
- 第五批：A.15 → A.14。
- B 阶段第一批（并行）：B.1、B.2、B.6、B.9、B.10。文件互不重叠：`shell.*`、`SettingsWindow+四个页签空壳`、`scheduler.*`、`board.*`、`today.*`。
- B 阶段第二批（并行）：B.3、B.5、B.7、B.8。各占自己的组件与 handler；这三个模块与 03/08 之间的跨模块断言（预览、追加、试播）留到 C.2 统一验。
- B 阶段第三批：B.4（依赖 B.8 的试播）。
- C 阶段严格串行：C.1 → C.2 →（C.3 与 C.4 并行）→ C.5。

跨模块断言归属：各模块 `cases/NN.ts` 只断言本模块自有界面与命令；涉及两个模块的链路（03 预览 → 07 页面、04 试播 → 08 锁屏、05 追加 → 10 清单、08 面板 → 10 窗口）统一写在 C.2 的 `tools/ui-check/cases/flows.ts`，由 C.2 执行。

## 6. 实施建议

### 6.1 技术选型

| 需求 | 方案 | 理由 |
|---|---|---|
| 单窗口内多界面切换 | `v-show` + `shell.win` 状态 | 原型就是三个窗口叠放；`v-show` 保留各窗口内部状态（滚动位置、输入内容），与原型一致 |
| Mock 挂载点 | 运行时替换 `commands.ts` 的传输函数 | 不改任何调用方；将来换成 `invoke` 只删一行 `installMock()` |
| 规则放置 | `src/mock/` 一份，Rust 阶段整体删除 | 避免规则散到界面里；删除面小、可控 |
| 样式 | 逐段抄原型 CSS + Element Plus 变量覆写 | 视觉一致的最短路径；`@layer od-layout` 原样保留保证层叠顺序 |
| Markdown | 自己写 30 行的解析与序列化 | 方言只有三种前缀与缩进两格，引入解析库反而要适配方言 |
| 图片相似度 | Chromium canvas 缩到 32×32 灰度算平均绝对差 | 零依赖，复用已有 CDP 页面 |
| 提示音与白噪音 | WebAudio 合成 | 原型即如此，不需要素材 |
| 时间与状态 | 全部存 ISO 字符串或分钟数 | 与契约字段一致，避免时区与浮点误差 |

### 6.2 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| 107 张截图配方的 DOM 钩子被 Element Plus 替换后失效 | 回归误报 | 3.4.3 第 2 条要求保留 `data-act`/`data-key`；A.14 跑通后先记录基线，再逐模块开发；`overrides.ts` 只处理脚本步骤，不改选择器 |
| 视觉相似度受字体、滚动条、动画影响 | 分数不稳 | `regress` 统一 1440×900、dpr 1、`prefers-reduced-motion: reduce`、截图前等 300 毫秒；阈值采用「相对基线 −0.03」而不是绝对值 |
| 十个模块并行时共享文件冲突 | 合并困难 | 文件隔离表：每个 B 任务只碰自己的 store、views、handler、`styles/modules/NN-*.css`、`cases/NN.ts`；共享文件（`App.vue`、`DockBar.vue`、`handlers/index.ts`、`contract.ts`）只在 A 阶段与 C 阶段改 |
| 元素多时 `#player` 在 900 高下溢出 | 锁屏布局错位 | 3.7.1 已定：`grid` 三段 + `min-height: 0`；C.4 必查 900 高截图 |
| Mock 调度每秒 tick 与 Vue 渲染冲突 | 卡顿 | tick 只改状态并发事件，事件合并到下一帧（用 `requestAnimationFrame` 节流）；只有到点才发重事件 |
| `ElDialog` 的 `id` 透传行为不确定 | 截图裁剪失败 | A.13 的 `ConfirmDialog` 先验证 `#dlg-confirm` 命中；透传不可用就在弹窗内层根节点写 id，裁剪框同样命中 |
| 素材版权 | 合规 | `credits.json` 原样复制到 `public/assets/`，交付报告注明来源 |

### 6.3 测试策略

- 单元（`tools/ui-check/cases/NN.ts`）：每条 Mock 规则与每个按钮至少一条；上限类（3 级、48 字、80 字、5–180 分钟、6 个稍后项、24 字分组名、240–600 宽度）各有边界反例。
- 集成（`cases/flows.ts`，C.2）：四条跨模块链路，逐步断言两个模块的界面同时变化。
- 视觉（`regress.ts`）：107 张对照，基线 + 阈值 + 差异登记。
- 冒烟（C.5）：`bun check`、`bun run build`、`cargo check`、`bun run tauri dev`，并人工过一遍 01 与 02 的检查清单。

### 6.4 关键文件与锚点

| 文件 | 锚点 | 为什么重要 |
|---|---|---|
| `src/api/contract.ts` | `COMMAND_GROUPS`、常量块 | 全部命令名与上限的唯一真源；先定它，十个模块才不会各写一套名字 |
| `src/mock/state.ts` | `MockState` 字段 | 三个模块共用同一份今日清单、同一份提醒列表；字段名改一次要改十个 handler |
| `src/mock/handlers/index.ts` | `import.meta.glob` | 决定模块并行时不冲突；若改成手写 import 就必须串行合并 |
| `src/layouts/DockBar.vue` | `#desktop`、`.stage`、`#dock` | 三个窗口叠放与任务栏的唯一宿主；A.12 定稿后 B 阶段不许改 |
| `tools/ui-check/regress.ts` | `overrides.ts` 映射、阈值 | 决定回归是护栏还是噪音；先跑通 00 组再推广 |

## 7. 验收标准

- [ ] `bun check` 通过，`src/**` 内无类型错误、无 `any`。
- [ ] `bun run build` 通过，`dist/` 产出可被 Tauri 加载。
- [ ] `cd src-tauri && cargo check` 通过（`tauri.conf.json` 改单窗口后仍能编译）。
- [ ] `bun run tauri dev` 打开一个窗口，1440×900，显示任务栏与设置中心，无 404、无未捕获异常。
- [ ] `bun run ui:regress`：107 张全部产出截图；无 FAIL；WARN 全部登记在 `accepted-deltas.md`。
- [ ] `bun run ui:cases`：全部 PASS，退出码 0；覆盖 3.6 各模块的验收要点与 3.7.1 的修正项。
- [ ] 十个模块的界面与原型同名截图在布局、字号、间距、文案上一致；差异只出现在 3.4.3 声明的位置。
- [ ] 三个主窗口互斥显示；关闭后无高亮；退出后只剩退出卡片；重启回设置中心。
- [ ] 设置保存/应用/取消三语义与脏标记的表现符合 3.3.4 第 2 条。
- [ ] 提醒到点（Mock 调度）能自动弹出角落卡；预提醒倒计时归零进入锁屏；暂停期间不弹。
- [ ] 健康锁屏正式与预览两种模式、两种暂停、完成层 15 秒自动关闭均可用。
- [ ] 锁屏任务面板与今日窗口同源：面板勾选后窗口立即变化，反之亦然。
- [ ] 深色配色下设置中心、看板、今日、锁屏均无不可读文字。
- [ ] 边界 grep：`invoke(`/`listen(` 只出现在 `src/api/commands.ts` 与 `src/api/events.ts`；`setInterval|setTimeout` 只出现在 `src/mock/`、`useClock.ts`、`VideoStage.vue`、`CornerCard.vue`、`PopupPage.vue`、`PrelockPage.vue`、`LockScreen.vue` 的计时显示中；`window.__jjMock` 不出现在 `src/views|components|layouts|stores|api`。
- [ ] `.screenshots/<时间戳>/` 下 12 张截图齐全并逐张核对通过。
- [ ] 交付报告列出：运行/预览/验证命令、与需求文档的偏离项（3.7.2 全部）、系统能力缺口（3.7.3 全部）、未修项及原因。

### 7.1 验证命令（工作目录 `D:/Project/jianjie-desktop-assistant`）

```bash
bun install                       # 首次与新依赖
bun check                         # vue-tsc，src/** 类型
bun run build                     # 生产构建
cd src-tauri && cargo check && cd ..   # Tauri 配置改动后仍可编译
bun run dev                       # 前台起 dev server（端口 1420），供下面两条脚本连
bun run ui:regress                # 另开终端；107 张截图对照，输出相似度与 FAIL
bun run ui:cases                  # 界面用例，输出 PASS/FAIL 计数
bun run tauri dev                 # 真机冒烟：单窗口 1440×900
```

前置条件：Node 不需要（全程 bun）；`C:/Program Files/Google/Chrome/Application/chrome.exe` 存在（`cdp.ts` 的候选路径）；dev server 已监听 1420；截图与基线写入 `tools/ui-check/out/` 与 `tools/ui-check/baseline.json`，提交前不清理（`out/` 加入 `.gitignore`）。

新增行为的最小验证（C.2 必跑）：`cases/flows.ts` 的「04 试播 → 锁屏预览」一条：进视频管理 → 选 v2 → 点试播 → 断言 `#player` 出现且 `#p-preview` 可见、`#p-remain` 从 01:00 递减 → 点「退出预览」→ 断言回到视频管理且 `v2` 仍选中。

## 8. 假设与应急

1. 假设原型 `assets/` 下的图片与 mp4 可以复制进仓库 `public/`（用于演示与截图）。若不允许入库，则改为运行时从 OpenDesign 项目目录读取；若两者都不可行，`seed.ts` 里把 `cover`/`src` 指向同样的路径并保留占位，截图回归的图片区域会与参考图不同，按 3.8 登记为 WARN。
2. 假设 `ElDialog` 会把 `id` 透传到对话框卡片根节点。若不透传，改在弹窗内层写 `id="dlg-xxx"`，并把 `crop` 的语义理解为「该卡片」而不是「dialog 元素」——两种写法截图结果一致，不需改配方。
3. 假设 `docs/模块需求/_tools/cdp.ts` 与 `shots/*.ts` 保持只读可用。若执行中它们被改动导致导入失败，改为把 `openPage` 复制到 `tools/ui-check/lib.ts`（保留原文件不动），并在交付报告注明复制来源。
4. 假设单窗口 1440×900 足以同时显示最小 1180×760 的看板与 1088 宽的设置中心。若某些截图在 1440×900 下裁切越界，`regress` 允许按配方 `crop` 的框自动扩展视口到 1600×1000，并在报告中记录哪些配方需要扩展。
5. 假设 Pinia 的 store 之间允许互相读取（如 08 读 10 的视图）。若出现循环依赖，统一改为「只读自己 store + 命令返回的 `also`」，禁止 store 互相 import。
6. 假设打字输入不会触发浏览器缩放或输入法候选窗影响截图。若 `fill` 步骤取到的是空值，先把焦点显式点到输入框再填，仍在失败的配方登记为 WARN 并说明。
7. 用户可能在中途要求改视觉（配色、字号、布局）。若与 `docs/模块需求/images/` 冲突，以用户当次要求为准，同时更新 `accepted-deltas.md`，不回头重写需求文档。

