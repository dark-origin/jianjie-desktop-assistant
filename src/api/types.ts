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

/** 设置中心的八个页签，决定左侧导航与右侧内容区。 */
export type SettingsTab =
  | 'general'
  | 'reminders'
  | 'lock'
  | 'video'
  | 'image'
  | 'today'
  | 'data'
  | 'noise';

/** 配色模式：浅色、深色、跟随系统。 */
export type ThemeMode = 'light' | 'dark' | 'system';

/** 弹窗页面与角落卡相对桌面的落点位置。 */
export type PopupPosition = 'bottomRight' | 'bottomLeft' | 'topRight' | 'topLeft' | 'center';

/** 托盘图标风格；历史上曾支持单色，现已只保留彩色。 */
export type TrayStyle = 'color';

/** 界面语言。 */
export type Lang = 'zh-CN' | 'ja-JP' | 'en-US';

/** 健康锁屏的退出方式，决定底部退出提示文案。 */
/** 锁屏退出方式；历史上曾支持多种手势，现只保留点击按钮。 */
export type ExitMethod = 'button';

/** 锁屏窗口上报的退出手势；是否真正退出由后端按退出方式判定。 */
export type ExitReason = 'button' | 'esc' | 'click' | 'double-click' | 'hotkey';

/** 可录入的四组热键在设置对象中的键名。 */
export type HotkeyKey = 'lockHotkey' | 'pauseHotkey' | 'boardHotkey' | 'taskHotkey' | 'settingsHotkey';

/** 布尔型设置项在设置对象中的键名，供 `flag` 命令定位。 */
export type FlagKey = 'autoStart' | 'trayOnly' | 'pauseWindow' | 'cueStart' | 'cueEnd';

/** 值型设置项在设置对象中的键名，供 `value` 系列命令定位。 */
export type ValueKey =
  | 'lang'
  | 'themeMode'
  | 'position'
  | 'pauseFrom'
  | 'pauseTo'
  | 'videoId'
  | 'duration'
  | 'advance'
  | 'preBody'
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
  | 'add'
  | 'wave';

/** 设置取值。每个字段在界面上的含义见 02 文档 5.1。 */
export interface AppConfig {
  /** 开机自启开关。 */
  autoStart: boolean;
  /** 启动后仅在托盘运行，依赖开机自启。 */
  trayOnly: boolean;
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
  /** 打开设置中心的热键组合。 */
  settingsHotkey: string[];
  /** 暂停时段开始时间，`HH:MM`。 */
  pauseFrom: string;
  /** 暂停时段结束时间，`HH:MM`。 */
  pauseTo: string;
  /** 默认锁屏视频 id，空串表示未指定。 */
  videoId: string;
  /** 内容文件夹；空串表示应用数据目录下的 `content`，由 Rust 解析成绝对路径。 */
  contentDir: string;
  /** 默认锁屏时长，分钟，1–180；提醒未单独设置时使用。 */
  duration: number;
  /** 锁屏预提醒的提前时间，秒；0 表示不预提醒。 */
  advance: number;
  /** 预提醒时间的显示单位，缺省分钟。 */
  advanceUnit?: DurationUnit;
  /** 预提醒正文，`{remaining}` 会替换成剩余时间。 */
  preBody: string;
  /** 健康锁屏退出方式。 */
  exitMethod: ExitMethod;
  /** 视频音量，0–100。 */
  volume: number;
  /** 提示音音量，0–100。 */
  cueVolume: number;
  /** 稍后选项，分钟，1–120，最多 6 个。 */
  snooze: number[];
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
  | 'lockDuration'
  | 'lockDurationUnit'
  | 'popupHoldUnit'
  | 'contentBg'
  | 'popupHold'
  | 'title'
  | 'body'
  | 'noiseEnabled'
  | 'noiseId';

/** 背景图片选择的特殊值：随机轮换。 */
export const RANDOM_CONTENT = 'random';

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
  /** 本提醒锁屏时长数值，单位取 `lockDurationUnit`；0 表示跟随默认时长。 */
  lockDuration: number;
  /** 锁屏时长的显示单位。 */
  lockDurationUnit?: DurationUnit;
  /** 提醒标题，支持 `{remaining}` 占位符。 */
  title: string;
  /** 正式锁屏页正文。 */
  body: string;
  /** 指定背景图 id，或特殊值。 */
  contentBg: string;
  /** 弹窗自动收起时长数值，单位取 `popupHoldUnit`；0 表示不自动收起。 */
  popupHold: number;
  /** 弹窗时长的显示单位。 */
  popupHoldUnit?: DurationUnit;
  /** 会话开始时是否播放背景音乐。 */
  noiseEnabled: boolean;
  /** 播放的背景音乐 id，`default` 表示跟随默认项。 */
  noiseId: string;
}

/** 提醒列表视图项，附带 Mock 生成的节奏说明文案。 */
export interface ReminderView extends Reminder {
  /** 列表第二行的节奏文案，如「间隔提醒 · 每 45 分钟（09:30–18:00）」。 */
  scheduleText: string;
  /** 类型文案「锁屏」或「弹窗」，列表与编辑区标签共用。 */
  kindLabel: string;
  /** 按 `gapUnit` 换算后的「提醒间隔」输入值。 */
  gapDisplay: number;
}

/** 提醒编辑区下拉里的内容选项：背景图片。 */
export interface ReminderContentOption {
  /** 内容 id，可直接写进 `contentBg`。 */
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
  /** 「背景图片」的可选内容。 */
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

/** 历史遗留字段：早期内置声源的种类，现仅用于兼容旧配置反序列化。 */
export type NoiseBuiltin = 'white' | 'pink' | 'rain';

/** 一条音频声源，全部来自用户导入。 */
export interface NoiseItem {
  /** 声源 id，形如 `noise-1`。 */
  id: string;
  /** 列表显示名。 */
  name: string;
  /** 音频文件地址。 */
  src: string;
  /** 历史遗留字段，恒为 `null`。 */
  builtin: NoiseBuiltin | null;
  /** 文件大小，字节。 */
  size: number;
  /** 音频时长，秒；解析失败时为 0，界面显示为「—」。 */
  duration: number;
}

/** 音频管理视图，设置中心音频页签与锁屏、弹窗共用。 */
export interface NoiseView {
  /** 全部声源，均来自用户导入。 */
  items: NoiseItem[];
  /** 默认声源 id，没有声源时为空串。 */
  defaultId: string;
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
  /** 创建时间，毫秒时间戳；旧数据可能没有。 */
  createdAt?: number;
  /** 完成时间，毫秒时间戳；未完成时没有。 */
  completedAt?: number;
}

/** 任务在界面上的视图项，附带子任务完成进度。 */
export interface TaskView extends TaskItem {
  /** 直接子任务的完成情况，没有子任务时为 `null`。 */
  children: { done: number; total: number } | null;
  /** 创建时间，毫秒时间戳；旧数据可能没有。 */
  createdAt?: number;
  /** 完成时间，毫秒时间戳；未完成时没有。 */
  completedAt?: number;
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
  /** 是否折叠。 */
  folded: boolean;
  /** 展示模式。 */
  mode: LaneMode;
  /** 所属类别 id；未分类为 `uncategorized`。 */
  categoryId: string;
  /** 分组内任务。 */
  tasks: TaskView[];
  /** 已完成任务数。 */
  done: number;
  /** 任务总数。 */
  total: number;
  /** 当前分组序列化后的 Markdown 文本，卡片与 Markdown 两种写法共用。 */
  mdText?: string;
}

/** 看板类别视图：导航栏里的一行。 */
export interface CategoryView {
  /** 类别 id；未分类为 `uncategorized`。 */
  id: Id;
  /** 显示名。 */
  name: string;
  /** 配色。 */
  color: string;
  /** 是否折叠。 */
  folded: boolean;
  /** 该类下分组数，导航栏右侧显示的数量。 */
  laneCount: number;
  /** 该类下已完成任务总数。 */
  done: number;
  /** 该类下任务总数。 */
  total: number;
  /** 该类下分组 id 列表，按看板显示顺序。 */
  laneIds: Id[];
}

/** 看板整页视图。 */
export interface BoardView {
  /** 全部分组，按展示顺序排列。 */
  lanes: LaneView[];
  /** 分组宽度，全组共用，240–600。 */
  laneWidth: number;
  /** 全部已完成任务数。 */
  done: number;
  /** 全部任务数。 */
  total: number;
  /** 卡片视图是否隐藏已完成任务。 */
  hideDone: boolean;
  /** 卡片视图是否把超出一行的标题折叠成单行省略号。 */
  foldTitle: boolean;
  /** 按显示顺序的类别视图；无类别时为空，不渲染导航栏。 */
  categories: CategoryView[];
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
  /** 背景音乐开关。 */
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
  /** 退出方式，供锁屏窗口判断点击与热键。 */
  exitMethod: ExitMethod;
  /** 休息开始提示音开关。 */
  cueStart: boolean;
  /** 休息结束提示音开关。 */
  cueEnd: boolean;
  /** 提示音音量，0–100。 */
  cueVolume: number;
  /** 可选背景音乐列表。 */
  noiseItems: NoiseItem[];
  /** 默认背景音乐 id。 */
  noiseDefaultId: string;
  /** 当前本地选择的背景音乐 id，空串表示关闭。 */
  noiseId: string;
}

/** 角落卡与整屏页共用的一张卡片数据，字段与 Rust 的 `ReminderCardView` 一致。 */
export interface ReminderCardView {
  /** 提醒类型。 */
  kind: ReminderKind;
  /** 来源提醒 id。 */
  reminderId: Id;
  /** 提醒名称，压在封面图左上角。 */
  flag: string;
  /** 封面图地址。 */
  img: string;
  /** 封面图替代文本。 */
  alt: string;
  /** 卡片标题。 */
  title: string;
  /** 卡片正文，已替换 `{remaining}`。 */
  text: string;
  /** 正文上方的分类说明：弹窗卡是节奏文案，预提醒卡是「锁屏预提醒」。 */
  kicker: string;
  /** 落点位置。 */
  position: PopupPosition;
  /** 倒计时秒数，由后端每秒下发。 */
  countdownSec: number;
  /** 稍后选项，分钟。 */
  snooze: number[];
  /** 视频缩略条数据。 */
  videos: LibraryItem[];
  /** 保留占位符的正文，预提醒页按倒计时实时替换。 */
  preBody: string;
  /** 落点显示名。 */
  positionLabel: string;
  /** 停留秒数，0 表示不自动收起。 */
  holdSec: number;
  /** 标题字符数。 */
  titleCount: number;
  /** 是否播放背景音乐。 */
  noiseEnabled: boolean;
  /** 播放的背景音乐 id。 */
  noiseId: string;
}

/** 角落卡视图：与卡片同形，保留旧名字供既有组件使用。 */
export type CornerCardView = ReminderCardView;

/** 整屏页卡片视图：与卡片同形，保留旧名字供既有组件使用。 */
export type PageCardView = ReminderCardView;

/** 会话形态。 */
export type SessionKind = 'none' | 'prelock' | 'popup' | 'lock';

/** 卡片类会话的显示形态。 */
export type SessionForm = 'corner' | 'fullscreen';

/** 健康锁屏的会话数据，字段与 Rust 的 `LockSessionView` 一致。 */
export interface LockSessionView {
  /** 是否预览。 */
  preview: boolean;
  /** 内容模式。 */
  mode: 'video' | 'image';
  /** 顶部小标题。 */
  kicker: string;
  /** 顶部时间文案。 */
  when: string;
  /** 主标题。 */
  title: string;
  /** 正文。 */
  body: string;
  /** 封面图地址。 */
  img: string;
  /** 背景图地址。 */
  bg: string;
  /** 背景替代文本。 */
  alt: string;
  /** 媒体标题。 */
  mediaTitle: string;
  /** 本次休息总时长，秒。 */
  durationSec: number;
  /** 已休息时长，秒。 */
  elapsedSec: number;
  /** 计时是否运行。 */
  playing: boolean;
  /** 是否已进入完成层。 */
  complete: boolean;
  /** 完成层标题。 */
  completeTitle: string;
  /** 完成层正文。 */
  completeText: string;
  /** 完成层自动关闭剩余秒数。 */
  autoCloseLeft: number;
  /** 底部退出提示。 */
  exitHint: string;
  /** 退出按钮文字。 */
  exitButtonText: string;
  /** 可选视频。 */
  videos: LibraryItem[];
  /** 视频总时长，秒。 */
  videoDuration: number;
  /** 当前视频是否有真实文件。 */
  videoHasFile: boolean;
  /** 是否舞台全屏。 */
  stageFullscreen: boolean;
  /** 退出方式，供锁屏窗口判断点击与热键。 */
  exitMethod: ExitMethod;
  /** 休息开始提示音开关。 */
  cueStart: boolean;
  /** 休息结束提示音开关。 */
  cueEnd: boolean;
  /** 音量，0–100。 */
  volume: number;
  /** 提示音音量，0–100。 */
  cueVolume: number;
  /** 是否播放背景音乐。 */
  noiseEnabled: boolean;
  /** 播放的背景音乐 id。 */
  noiseId: string;
}

/** 当前会话视图。 */
export interface SessionView {
  /** 会话形态。 */
  kind: SessionKind;
  /** 卡片显示形态。 */
  form: SessionForm;
  /** 是否预览。 */
  preview: boolean;
  /** 卡片数据，非卡片会话为 `null`。 */
  card: ReminderCardView | null;
  /** 锁屏数据，非锁屏会话为 `null`。 */
  lock: LockSessionView | null;
  /** 提醒是否暂停中。 */
  paused: boolean;
  /** 可选背景音乐列表。 */
  noises: NoiseItem[];
  /** 默认背景音乐 id。 */
  noiseDefaultId: string;
}

/** 调度视图：暂停状态、状态文字与下次触发表。 */
export interface SchedulerView {
  /** 是否处于暂停中。 */
  paused: boolean;
  /** 暂停来源。 */
  pauseSource: PauseSource | null;
  /** 设置页的状态文字。 */
  pauseStatusText: string;
  /** 托盘菜单项的状态文字。 */
  menuPauseText: string;
  /** 每个提醒的下次触发时间戳。 */
  nextFireAt: Record<Id, number>;
}

/** 打开会话的请求。 */
export interface PreviewRequest {
  /** 要打开的会话形态。 */
  kind: SessionKind;
  /** 卡片显示形态，省略时整屏。 */
  form?: SessionForm;
  /** 直接给一条提醒（提醒管理里的预览用）。 */
  reminder?: Reminder;
  /** 按 id 取提醒。 */
  reminderId?: Id;
  /** 内容库条目 id，用于试播。 */
  itemId?: Id;
}

/** 六个共享域：由设置中心、看板、今日任务、锁屏四个窗口共同写入。 */
export interface SharedData {
  /** 上次保存的设置。 */
  configSaved: AppConfig;
  /** 已生效的设置。 */
  configApplied: AppConfig;
  /** 上次保存的提醒。 */
  remindersSaved: Reminder[];
  /** 内容库。 */
  library: { items: LibraryItem[]; defaultVideoId: Id | null };
  /** 模板列表，后端原样透传。 */
  templates: unknown;
  /** 看板，只含 `lanes`、`laneWidth`。 */
  board: { lanes: unknown[]; laneWidth: number };
  /** 今日清单，只含 `items`。 */
  today: { items: unknown[] };
}

/** 共享数据快照。 */
export interface Snapshot {
  /** 版本号，每次提交加一；未初始化时为 0。 */
  revision: number;
  /** 是否已经写入过基准数据。 */
  initialized: boolean;
  /** 数据本体；未初始化时为 `null`。 */
  data: SharedData | null;
}

/** 共享数据变更事件载荷。 */
export interface DataChangedPayload extends Snapshot {
  /** 来源窗口标识，空串表示来自后端。 */
  source: string;
}

/** 提示条入队参数。 */
export interface ToastConfig {
  /** 语义色，省略为成功。 */
  kind?: ToastKind;
  /** 标题。 */
  title: string;
  /** 正文。 */
  body?: string;
  /** 是否延长显示。 */
  sticky?: boolean;
  /** 按钮文案。 */
  actionLabel?: string | null;
  /** 按钮要执行的命令。 */
  actionAct?: string | null;
  /** 命令入参。 */
  actionArgs?: Record<string, unknown>;
}

/** 窗口几何与状态，供真机用例断言。 */
export interface WindowState {
  /** 是否可见。 */
  visible: boolean;
  /** 是否聚焦。 */
  focused: boolean;
  /** 是否最大化。 */
  maximized: boolean;
  /** 左上角坐标。 */
  position: [number, number];
  /** 宽高。 */
  size: [number, number];
}

/** 托盘对外状态。 */
export interface TrayState {
  /** 圆点状态。 */
  dotState: TrayDotState;
  /** 菜单项文字。 */
  pauseText: string;
  /** 图标风格。 */
  trayStyle: TrayStyle;
  /** 托盘图标是否已经建立。 */
  present: boolean;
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

/** 应用外壳视图：只剩窗口标识、设置页签与热键录入项。 */
export interface ShellView {
  /** 当前打开的主窗口，联调台用来决定显示哪一个；真实多窗口下只用于联调。 */
  win: WindowName | null;
  /** 设置中心当前页签。 */
  settingsTab: SettingsTab;
  /** 正在录入的热键项，未录入时为 `null`。 */
  hotkeyRecording: HotkeyKey | null;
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
  /** 已生效的配色模式，用于换主题（与草稿分开，避免未保存的改动提前生效）。 */
  appliedThemeMode: ThemeMode;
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

/** 角落提醒卡的视图状态：与卡片同形。 */
export type CornerCardViewLegacy = ReminderCardView;
