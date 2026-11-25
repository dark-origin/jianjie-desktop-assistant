/**
 * 前端数据与视图状态类型集合。
 *
 * 本文件是 `src/api` 契约的类型部分：界面只消费这里的对象，
 * 业务规则与取值计算全部由 Mock（Rust 完成后由命令层）产生。
 * 字段名统一 camelCase，枚举值与需求文档、原型取值保持一致。
 */

/** 实体标识。Mock 新建时用 `i` + 时间戳 36 进制。 */
export type Id = string;

/** 三个主窗口的标识，对应任务栏三个入口与 `shell.win`。 */
export type WindowName = 'settings' | 'board' | 'today';

/** 设置中心的七个页签，决定左侧导航与右侧内容区。 */
export type SettingsTab = 'general' | 'reminders' | 'lock' | 'video' | 'image' | 'today' | 'data';

/** 配色模式：浅色、深色、跟随系统。 */
export type ThemeMode = 'light' | 'dark' | 'system';

/** 弹窗页面与角落卡相对桌面的落点位置。 */
export type PopupPosition = 'bottomRight' | 'bottomLeft' | 'topRight' | 'topLeft' | 'center';

/** 托盘图标的颜色风格：彩色或单色。 */
export type TrayStyle = 'color' | 'mono';

/** 界面语言。 */
export type Lang = 'zh-CN' | 'ja-JP' | 'en-US';

/** 健康锁屏的退出方式，决定底部退出提示文案。 */
export type ExitMethod = 'button' | 'esc' | 'click' | 'doubleClick' | 'hotkey';

/** 可录入的四组热键在设置对象中的键名。 */
export type HotkeyKey = 'lockHotkey' | 'pauseHotkey' | 'boardHotkey' | 'taskHotkey';

/** 布尔型设置项在设置对象中的键名，供 `flag` 命令定位。 */
export type FlagKey = 'autoStart' | 'pauseWindow' | 'cueStart' | 'cueEnd';

/** 值型设置项在设置对象中的键名，供 `value` 系列命令定位。 */
export type ValueKey =
  | 'lang'
  | 'themeMode'
  | 'trayStyle'
  | 'position'
  | 'pauseFrom'
  | 'pauseTo'
  | 'videoId'
  | 'duration'
  | 'exitMethod'
  | 'volume'
  | 'cueVolume';

/** 任务栏托盘按钮圆点的四种状态，优先级由 Mock 决定。 */
export type TrayDotState = 'normal' | 'reminding' | 'paused' | 'eyecare';

/** 暂停来源：用户手动、时段内自动、全屏播放。 */
export type PauseSource = 'manual' | 'window' | 'stage';

/** 提示条的三种语义色：成功、警告、护眼。 */
export type ToastKind = 'ok' | 'warn' | 'eye';

/** 内置图标的名称，对应 `icons.ts` 的图标表。 */
export type IconName =
  | 'plus'
  | 'close'
  | 'check'
  | 'clock'
  | 'edit'
  | 'chevron'
  | 'down'
  | 'grip'
  | 'play'
  | 'pause'
  | 'code'
  | 'columns'
  | 'sliders'
  | 'keyboard'
  | 'bell'
  | 'lock'
  | 'palette'
  | 'data'
  | 'video'
  | 'image'
  | 'text'
  | 'box'
  | 'eye'
  | 'trash'
  | 'folder'
  | 'list'
  | 'add';

/** 设置取值。每个字段在界面上的含义见 02 文档 5.1。 */
export interface AppConfig {
  /** 开机自启开关。 */
  autoStart: boolean;
  /** 是否启用暂停时段。 */
  pauseWindow: boolean;
  /** 休息开始提示音。 */
  cueStart: boolean;
  /** 休息结束提示音。 */
  cueEnd: boolean;
  /** 界面语言。 */
  lang: Lang;
  /** 配色模式，即时生效。 */
  themeMode: ThemeMode;
  /** 托盘图标风格。 */
  trayStyle: TrayStyle;
  /** 弹窗落点位置，即时生效。 */
  position: PopupPosition;
  /** 锁屏热键组合。 */
  lockHotkey: string[];
  /** 暂停热键组合。 */
  pauseHotkey: string[];
  /** 打开看板的热键组合。 */
  boardHotkey: string[];
  /** 打开今日任务的热键组合。 */
  taskHotkey: string[];
  /** 暂停时段开始时间，`HH:MM`。 */
  pauseFrom: string;
  /** 暂停时段结束时间，`HH:MM`。 */
  pauseTo: string;
  /** 默认锁屏视频 id，空串表示未指定。 */
  videoId: string;
  /** 休息时长，分钟，1–180。 */
  duration: number;
  /** 健康锁屏退出方式。 */
  exitMethod: ExitMethod;
  /** 视频音量，0–100。 */
  volume: number;
  /** 提示音音量，0–100。 */
  cueVolume: number;
  /** 稍后选项，分钟，1–120，最多 6 个。 */
  snooze: number[];
  /** 看板分组行数，取消时还原。 */
  boardLines: 1 | 2 | 3;
}

/** 提醒类型：锁屏型或弹窗型，新增时定死。 */
export type ReminderKind = 'lock' | 'popup';

/** 提醒节奏：定时或多组时间点、固定间隔。 */
export type ReminderMode = 'fixed' | 'interval';

/** 「提醒间隔」与「提前时间」在编辑区里的显示单位。 */
export type DurationUnit = 'sec' | 'min' | 'hour';

/** 提醒编辑器里可被字段命令修改的字段名。 */
export type ReminderField =
  | 'name'
  | 'gap'
  | 'from'
  | 'to'
  | 'advance'
  | 'contentVideo'
  | 'contentBg'
  | 'popupHold'
  | 'title'
  | 'preBody'
  | 'body'
  | 'showVideo';

/** 视频选择的特殊值：随机轮换。 */
export const RANDOM_CONTENT = 'random';

/** 视频选择的特殊值：不显示视频，改用背景图。 */
export const NO_VIDEO = 'none';

/** 提醒配置，编辑区直接绑定的数据。 */
export interface Reminder {
  /** 提醒 id。 */
  id: Id;
  /** 提醒名称。 */
  name: string;
  /** 提醒类型。 */
  kind: ReminderKind;
  /** 启用开关。 */
  enabled: boolean;
  /** 节奏模式。 */
  mode: ReminderMode;
  /** 间隔分钟数，5–180。 */
  gap: number;
  /** 「提醒间隔」的显示单位，缺省分钟；切到小时时只在整小时下保留。 */
  gapUnit?: DurationUnit;
  /** 生效时段开始，`HH:MM`。 */
  from: string;
  /** 生效时段结束，`HH:MM`。 */
  to: string;
  /** 定时模式的多组时间点。 */
  times: string[];
  /** 提前时间，秒，0–3600，仅锁屏型。 */
  advance: number;
  /** 「提前时间」的显示单位，缺省分钟。 */
  advanceUnit?: DurationUnit;
  /** 提醒标题，支持 `{remaining}` 占位符。 */
  title: string;
  /** 预提醒页正文。 */
  preBody: string;
  /** 正式锁屏页正文。 */
  body: string;
  /** 是否显示视频。 */
  showVideo: boolean;
  /** 指定视频 id，或 `RANDOM_CONTENT` / `NO_VIDEO`。 */
  contentVideo: string;
  /** 指定背景图 id，或特殊值。 */
  contentBg: string;
  /** 弹窗自动收起秒数，0 表示不自动收起。 */
  popupHold: number;
}

/** 提醒列表视图项，附带 Mock 生成的节奏说明文案。 */
export interface ReminderView extends Reminder {
  /** 列表第二行的节奏文案，如「间隔提醒 · 每 45 分钟（09:30–18:00）」。 */
  scheduleText: string;
  /** 类型文案「锁屏」或「弹窗」，列表与编辑区标签共用。 */
  kindLabel: string;
  /** 按 `gapUnit` 换算后的「提醒间隔」输入值。 */
  gapDisplay: number;
  /** 按 `advanceUnit` 换算后的「提前时间」输入值。 */
  advanceDisplay: number;
}

/** 提醒编辑区下拉里的内容选项：视频或背景图。 */
export interface ReminderContentOption {
  /** 内容 id，可直接写进 `contentVideo` / `contentBg`。 */
  id: Id;
  /** 下拉里显示的名称。 */
  title: string;
}

/** 提醒管理页的整页视图。 */
export interface RemindersView {
  /** 全部提醒。 */
  reminders: ReminderView[];
  /** 当前选中的提醒 id。 */
  selectedId: Id;
  /** 选中项是否允许删除（仅剩一条时禁用）。 */
  canDeleteSelected: boolean;
  /** 「弹出内容 · 视频」的可选内容。 */
  videos: ReminderContentOption[];
  /** 「弹出内容 · 背景」的可选内容。 */
  backgrounds: ReminderContentOption[];
}

/** 内容库条目类型：视频或背景图。 */
export type LibraryKind = 'video' | 'image';

/** 内容库条目，视频与背景图共用同一结构。 */
export interface LibraryItem {
  /** 内容 id。 */
  id: Id;
  /** 内容类型。 */
  type: LibraryKind;
  /** 标题，可在详情区编辑。 */
  title: string;
  /** 封面图地址。 */
  cover: string;
  /** 视频文件地址，背景图为空串。 */
  src: string;
  /** 时长，秒。 */
  duration: number;
  /** 卡片角标提示文案。 */
  tip: string;
  /** 无障碍替代文本。 */
  alt: string;
}

/** 内容库整页视图，视频页签与背景图页签共用。 */
export interface LibraryView {
  /** 当前页签下的条目。 */
  items: LibraryItem[];
  /** 默认锁屏视频 id，`null` 表示未指定。 */
  defaultVideoId: string | null;
  /** 默认锁屏视频标题，未指定时为「未指定」。 */
  defaultVideoTitle: string;
  /** 内容文件夹路径，Mock 阶段只显示。 */
  dirPath: string;
}

/** 任务层级，1 为一级、3 为最深层。 */
export type TaskLevel = 1 | 2 | 3;

/** 任务的存储结构，模板与看板、今日清单共用。 */
export interface TaskItem {
  /** 任务 id。 */
  id: Id;
  /** 任务标题。 */
  title: string;
  /** 层级。 */
  level: TaskLevel;
  /** 是否完成。 */
  done: boolean;
}

/** 任务在界面上的视图项，附带子任务完成进度。 */
export interface TaskView extends TaskItem {
  /** 直接子任务的完成情况，没有子任务时为 `null`。 */
  children: { done: number; total: number } | null;
}

/** 今日任务模板。 */
export interface Template {
  /** 模板 id。 */
  id: Id;
  /** 模板名称。 */
  name: string;
  /** 模板条目，附带子任务完成进度供列表展示。 */
  items: TaskView[];
}

/** 模板管理页的整页视图。 */
export interface TemplatesView {
  /** 全部模板。 */
  templates: Template[];
  /** 当前选中的模板 id；没有模板时为空串。 */
  selectedId: Id;
  /** 是否处于 Markdown 视图，切换页签后仍保持。 */
  markdownMode: boolean;
  /** 选中模板序列化后的 Markdown 文本；没有模板时为空串。 */
  markdownText: string;
}

/** 模板追加弹窗的视图数据。 */
export interface TemplateAppendView {
  /** 来源模板 id。 */
  templateId: Id;
  /** 可勾选的条目及其是否已在今日清单中。 */
  items: { itemId: Id; title: string; level: TaskLevel; inToday: boolean }[];
  /** 当前勾选的条目 id。 */
  checkedIds: Id[];
  /** 是否允许追加（至少勾选一条）。 */
  canAppend: boolean;
  /** 勾选计数文案。 */
  countText: string;
}

/** 看板分组的展示模式：任务卡或 Markdown 文本。 */
export type LaneMode = 'card' | 'md';

/** 看板单个分组的视图。 */
export interface LaneView {
  /** 分组 id。 */
  id: Id;
  /** 分组名称。 */
  name: string;
  /** 分组主题色。 */
  color: string;
  /** 所在行号，从 0 开始。 */
  row: number;
  /** 是否折叠。 */
  folded: boolean;
  /** 展示模式。 */
  mode: LaneMode;
  /** 分组内任务。 */
  tasks: TaskView[];
  /** 已完成任务数。 */
  done: number;
  /** 任务总数。 */
  total: number;
}

/** 看板整页视图。 */
export interface BoardView {
  /** 全部分组，按展示顺序排列。 */
  lanes: LaneView[];
  /** 当前分组行数。 */
  lines: 1 | 2 | 3;
  /** 分组宽度，全组共用，240–600。 */
  laneWidth: number;
  /** 是否已最大化窗口。 */
  maxed: boolean;
  /** 全部已完成任务数。 */
  done: number;
  /** 全部任务数。 */
  total: number;
}

/** 今日任务窗口的视图。 */
export interface TodayView {
  /** 今日任务清单。 */
  items: TaskView[];
  /** 已完成数。 */
  done: number;
  /** 总数。 */
  total: number;
  /** 顶部日期文案，如「11 月 25 日 · 周二」。 */
  dateText: string;
  /** 是否处于 Markdown 视图。 */
  markdownMode: boolean;
  /** 清单序列化后的 Markdown 文本，供 Markdown 视图直接展示与回写。 */
  markdownText?: string;
}

/** 健康锁屏（播放器）的视图状态。 */
export interface PlayerView {
  /** 锁屏是否打开。 */
  open: boolean;
  /** 是否为预览模式。 */
  preview: boolean;
  /** 内容模式：视频或背景图。 */
  mode: 'video' | 'image';
  /** 顶部小标题。 */
  kicker: string;
  /** 顶部时间文案。 */
  when: string;
  /** 锁屏主标题。 */
  title: string;
  /** 锁屏正文，已替换 `{remaining}`。 */
  body: string;
  /** 背景图地址。 */
  img: string;
  /** 背景色。 */
  bg: string;
  /** 背景图替代文本。 */
  alt: string;
  /** 媒体标题。 */
  mediaTitle: string;
  /** 本次休息总时长，秒。 */
  durationSec: number;
  /** 已休息时长，秒。 */
  elapsedSec: number;
  /** 计时是否运行。 */
  playing: boolean;
  /** 是否静音。 */
  muted: boolean;
  /** 当前音量，0–100。 */
  volume: number;
  /** 白噪音开关。 */
  whiteNoise: boolean;
  /** 是否处于舞台全屏。 */
  stageFullscreen: boolean;
  /** 任务面板是否展开。 */
  tasksOpen: boolean;
  /** 是否已进入完成层。 */
  complete: boolean;
  /** 完成层标题。 */
  completeTitle: string;
  /** 完成层正文。 */
  completeText: string;
  /** 完成层自动关闭剩余秒数。 */
  autoCloseLeft: number;
  /** 底部退出提示文案。 */
  exitHint: string;
  /** 退出按钮文字。 */
  exitButtonText: string;
  /** 可选视频列表。 */
  videos: LibraryItem[];
  /** 当前视频索引。 */
  videoIndex: number;
  /** 视频是否在播放。 */
  videoPlaying: boolean;
  /** 视频总时长，秒。 */
  videoDuration: number;
  /** 视频进度，秒。 */
  videoElapsed: number;
  /** 当前视频是否有真实文件。 */
  videoHasFile: boolean;
}

/** 弹窗页与预提醒页上的卡片数据。 */
export interface PageCardView {
  /** 提醒类型。 */
  kind: ReminderKind;
  /** 卡片标题。 */
  title: string;
  /** 卡片上方的一行分类说明：弹窗页是节奏文案，预提醒页是「锁屏预提醒」。 */
  kicker: string;
  /** 卡片正文前置段落，预提醒页保留未替换的 `{remaining}` 供倒计时同步。 */
  preBody: string;
  /** 卡片正文，已替换 `{remaining}`。 */
  body: string;
  /** 卡片封面图地址。 */
  img: string;
  /** 封面图替代文本。 */
  alt: string;
  /** 落点位置。 */
  position: PopupPosition;
  /** 位置显示名。 */
  positionLabel: string;
  /** 自动收起倒计时秒数。 */
  countdownSec: number;
  /** 停留秒数，0 表示不自动收起。 */
  holdSec: number;
  /** 稍后选项，分钟。 */
  snooze: number[];
  /** 来源提醒 id。 */
  reminderId: Id;
  /** 标题字符数。 */
  titleCount: number;
}

/** 整屏提醒页的视图状态。 */
export interface PageSceneView {
  /** 是否打开。 */
  open: boolean;
  /** 页面形态：弹窗页或预提醒页。 */
  variant: 'popup' | 'prelock';
  /** 卡片数据，关闭时为 `null`。 */
  card: PageCardView | null;
  /** 视频弹窗状态，与提醒页同属展示域，关闭时为 `open=false`。 */
  video: VideoModalView;
}

/**
 * 视频弹窗状态：从角落弹窗卡的视频缩略条打开的小播放窗口。
 *
 * 只承载弹窗自己的播放进度与音量，不参与健康锁屏的计时。
 */
export interface VideoModalView {
  /** 是否打开。 */
  open: boolean;
  /** 内容库条目 id。 */
  itemId: Id;
  /** 视频标题。 */
  title: string;
  /** 封面图地址。 */
  cover: string;
  /** 封面图替代文本。 */
  alt: string;
  /** 画面左下角的时长角标，如「视频 · 00:11」。 */
  badge: string;
  /** 视频总时长，秒。 */
  durationSec: number;
  /** 当前播放进度，秒。 */
  elapsedSec: number;
  /** 是否在播放。 */
  playing: boolean;
  /** 是否静音。 */
  muted: boolean;
  /** 本次音量，0–100。 */
  volume: number;
  /** 是否最大化。 */
  maxed: boolean;
}

/** 角落提醒卡的视图状态。 */
export interface CornerCardView {
  /** 是否打开。 */
  open: boolean;
  /** 来源提醒 id。 */
  reminderId: Id;
  /** 提醒类型，决定卡片形态。 */
  kind: ReminderKind;
  /** 提醒名称，压在封面图左上角。 */
  flag: string;
  /** 封面图地址。 */
  img: string;
  /** 封面图替代文本。 */
  alt: string;
  /** 卡片标题。 */
  title: string;
  /** 卡片正文。 */
  text: string;
  /** 正文上方的分类说明：弹窗卡是节奏文案，预提醒卡是「锁屏预提醒」。 */
  kicker: string;
  /** 落点位置。 */
  position: PopupPosition;
  /** 倒计时秒数。 */
  countdownSec: number;
  /** 稍后选项，分钟。 */
  snooze: number[];
  /** 视频缩略条数据。 */
  videos: LibraryItem[];
}

/** 单条提示条。 */
export interface ToastItem {
  /** 提示条 id。 */
  id: string;
  /** 语义色。 */
  kind: ToastKind;
  /** 标题。 */
  title: string;
  /** 正文。 */
  body: string;
  /** 是否常驻（延长显示时间）。 */
  sticky: boolean;
  /** 操作按钮文案，无操作时为 `null`。 */
  actionLabel: string | null;
  /** 操作按钮要执行的命令 id；`null` 表示按钮只关闭提示条。 */
  actionAct?: string | null;
  /** 操作命令的入参。 */
  actionArgs?: Record<string, unknown>;
}

/** 应用外壳视图：任务栏、窗口、菜单、托盘与提示条共用的状态。 */
export interface ShellView {
  /** 当前打开的主窗口，全部收起时为 `null`。 */
  win: WindowName | null;
  /** 是否处于退出态（只显示退出卡片）。 */
  appQuit: boolean;
  /** 设置是否有未保存改动。 */
  dirty: boolean;
  /** 当前生效配色。 */
  theme: 'light' | 'dark';
  /** 提醒是否暂停。 */
  paused: boolean;
  /** 暂停来源。 */
  pauseReason: PauseSource | null;
  /** 设置页的暂停状态文字。 */
  pauseStatusText: string;
  /** 任务栏暂停胶囊文案。 */
  pillText: string;
  /** 托盘菜单暂停项右侧文字。 */
  menuPauseText: string;
  /** 暂停至时间，`HH:MM`，无则 `null`。 */
  pausedUntil: string | null;
  /** 托盘圆点状态。 */
  dotState: TrayDotState;
  /** 托盘菜单是否展开。 */
  trayMenuOpen: boolean;
  /** 页面预览菜单是否展开。 */
  previewMenuOpen: boolean;
  /** 设置中心当前页签。 */
  settingsTab: SettingsTab;
  /** 生效的弹窗落点位置。 */
  position: PopupPosition;
  /** 当前显示的提示条。 */
  toasts: ToastItem[];
  /** 正在录入的热键项，未录入时为 `null`。 */
  hotkeyRecording: HotkeyKey | null;
  /** 任务栏时钟文案。 */
  clock: string;
  /** 看板是否最大化。 */
  boardMaxed: boolean;
}

/** 设置中心视图：设置取值、脏标记与只读信息。 */
export interface SettingsView {
  /** 当前草稿设置。 */
  config: AppConfig;
  /** 是否存在未保存改动。 */
  dirty: boolean;
  /** 暂停状态文字。 */
  pauseStatusText: string;
  /** 内容库文件夹路径。 */
  libraryDir: string;
  /** 版本号文案。 */
  version: string;
  /** 数据页导出弹窗里的配置 JSON，`cfg-export` 生成；其余时刻为空串。 */
  exportText: string;
}
