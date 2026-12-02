//! 全部数据结构的唯一定义处。
//!
//! 这里的字段名与前端 `src/api/types.ts` 逐个对应：结构体一律 `rename_all =
//! "camelCase"`，枚举取值写成与前端字符串字面量完全一致的 name，避免序列化后
//! 两边对不上。规则函数只接收这些类型，不读系统时钟、不碰文件。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 实体标识：沿用前端的字符串 id。
pub type Id = String;

/// 毫秒时间戳，沿用旧模块的别名。
pub type Timestamp = i64;

/// 界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    /// 简体中文。
    #[serde(rename = "zh-CN")]
    ZhCn,
    /// 日语。
    #[serde(rename = "ja-JP")]
    JaJp,
    /// 英语。
    #[serde(rename = "en-US")]
    EnUs,
}

/// 配色模式，`system` 表示跟随系统。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// 浅色。
    Light,
    /// 深色。
    Dark,
    /// 跟随系统。
    System,
}

/// 托盘图标风格；历史上曾支持单色，现已只保留彩色，字段为兼容旧配置而保留。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayStyle {
    /// 彩色。
    Color,
}

/// 角落卡与提示条的落点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PopupPosition {
    /// 右下角。
    BottomRight,
    /// 左下角。
    BottomLeft,
    /// 右上角。
    TopRight,
    /// 左上角。
    TopLeft,
    /// 屏幕中央。
    Center,
}

/// 健康锁屏的退出方式；历史上曾支持 Esc/单击/双击/热键，现只保留点击退出按钮。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExitMethod {
    /// 只能点退出按钮。
    Button,
}

/// 用户退出锁屏的手势来源。
///
/// 视图只上报「用户做了什么手势」，是否允许退出由会话层按已生效的退出方式判定，
/// 这样 Esc、点击、热键等路径不必各自复制一份规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExitReason {
    /// 点了退出按钮。
    Button,
    /// 按了 Esc。
    Esc,
    /// 单击画面。
    Click,
    /// 双击画面。
    DoubleClick,
    /// 按了立即锁屏热键。
    Hotkey,
}

/// 提醒类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderKind {
    /// 锁屏提醒。
    Lock,
    /// 弹窗提醒。
    Popup,
}

/// 提醒节奏。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderMode {
    /// 定时提醒。
    Fixed,
    /// 间隔提醒。
    Interval,
}

/// 时长类字段的显示单位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DurationUnit {
    /// 秒。
    Sec,
    /// 分钟。
    Min,
    /// 小时。
    Hour,
}

/// 内容库条目类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryKind {
    /// 视频。
    Video,
    /// 背景图。
    Image,
}

/// 暂停来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PauseSource {
    /// 用户手动暂停。
    Manual,
    /// 暂停时段。
    Window,
    /// 舞台全屏播放。
    Stage,
}

/// 托盘圆点状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayDotState {
    /// 常态绿点。
    Normal,
    /// 有提醒弹出，橙点闪动。
    Reminding,
    /// 暂停，灰点。
    Paused,
    /// 健康锁屏，绿点带光晕。
    Eyecare,
}

/// 提示条语义色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToastKind {
    /// 成功。
    Ok,
    /// 警告。
    Warn,
    /// 护眼。
    Eye,
}

/// 设置取值；字段含义见需求 02 的 5.1。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    /// 开机自启开关。
    pub auto_start: bool,
    /// 启动后仅在托盘运行，依赖开机自启（需求 R02-07）。
    ///
    /// 存档早于该字段时按默认值 `true` 读回，避免旧数据加载失败。
    #[serde(default = "default_tray_only")]
    pub tray_only: bool,
    /// 是否启用暂停时段。
    pub pause_window: bool,
    /// 休息开始提示音。
    pub cue_start: bool,
    /// 休息结束提示音。
    pub cue_end: bool,
    /// 界面语言。
    pub lang: Lang,
    /// 配色模式。
    pub theme_mode: ThemeMode,
    /// 托盘图标风格。
    pub tray_style: TrayStyle,
    /// 弹窗落点。
    pub position: PopupPosition,
    /// 立即锁屏热键。
    pub lock_hotkey: Vec<String>,
    /// 暂停热键。
    pub pause_hotkey: Vec<String>,
    /// 打开看板热键。
    pub board_hotkey: Vec<String>,
    /// 打开今日任务热键。
    pub task_hotkey: Vec<String>,
    /// 打开设置中心热键。
    #[serde(default = "default_settings_hotkey")]
    pub settings_hotkey: Vec<String>,
    /// 暂停时段开始，`HH:MM`。
    pub pause_from: String,
    /// 暂停时段结束，`HH:MM`。
    pub pause_to: String,
    /// 默认锁屏视频 id，空串表示未指定。
    pub video_id: String,
    /// 内容文件夹。空串表示「应用数据目录下的 `content`」，由应用层解析成绝对路径，
    /// 因此存档在换机器或换用户后仍然可用。
    #[serde(default = "default_content_dir")]
    pub content_dir: String,
    /// 默认锁屏时长，分钟；提醒未单独设置时使用。
    pub duration: u32,
    /// 锁屏预提醒的提前时间，秒；0 表示不预提醒。
    #[serde(default)]
    pub advance: u32,
    /// 预提醒时间的显示单位。
    #[serde(default)]
    pub advance_unit: Option<DurationUnit>,
    /// 预提醒正文，`{remaining}` 会替换成剩余时间。
    #[serde(default)]
    pub pre_body: String,
    /// 健康锁屏退出方式。
    pub exit_method: ExitMethod,
    /// 视频音量，0–100。
    pub volume: u8,
    /// 提示音音量，0–100。
    pub cue_volume: u8,
    /// 稍后选项，分钟。
    pub snooze: Vec<u32>,
}

/// `tray_only` 的缺省值：启动后只在托盘。
fn default_tray_only() -> bool {
    true
}

/// `content_dir` 的缺省值：空串，由应用层解析为应用数据目录下的 `content`。
fn default_content_dir() -> String {
    String::new()
}

/// 时长类字段的默认显示单位：分钟。
fn default_duration_unit() -> DurationUnit {
    DurationUnit::Min
}

/// 打开设置中心的默认热键。
pub fn default_settings_hotkey() -> Vec<String> {
    vec!["Ctrl".into(), "Alt".into(), "S".into()]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            auto_start: true,
            tray_only: true,
            pause_window: false,
            cue_start: true,
            cue_end: true,
            lang: Lang::ZhCn,
            theme_mode: ThemeMode::Light,
            tray_style: TrayStyle::Color,
            position: PopupPosition::BottomRight,
            lock_hotkey: vec!["Ctrl".into(), "Alt".into(), "L".into()],
            pause_hotkey: vec!["Ctrl".into(), "Alt".into(), "P".into()],
            board_hotkey: vec!["Ctrl".into(), "Alt".into(), "B".into()],
            task_hotkey: vec!["Ctrl".into(), "Alt".into(), "T".into()],
            settings_hotkey: default_settings_hotkey(),
            pause_from: "12:00".into(),
            pause_to: "13:30".into(),
            video_id: "v1".into(),
            content_dir: String::new(),
            duration: 20,
            advance: 300,
            advance_unit: Some(DurationUnit::Min),
            pre_body: "还有 {remaining}就要休息了。".into(),
            exit_method: ExitMethod::Button,
            volume: 60,
            cue_volume: 60,
            snooze: vec![1, 3, 5, 10, 15],
        }
    }
}

/// 内置白噪音声源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseBuiltin {
    /// 白噪音。
    White,
    /// 粉红噪音。
    Pink,
    /// 雨声。
    Rain,
}

/// 一条白噪音声源。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoiseItem {
    /// 声源 id。
    pub id: Id,
    /// 显示名称。
    pub name: String,
    /// 音频文件地址，内置声源为空串。
    pub src: String,
    /// 内置声源种类，导入的声源为 `None`。
    #[serde(default)]
    pub builtin: Option<NoiseBuiltin>,
    /// 文件字节数，内置声源为 0。
    pub size: u64,
}

/// 白噪音库。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoiseLibrary {
    /// 全部声源，内置三条在前。
    pub items: Vec<NoiseItem>,
    /// 默认声源 id。
    pub default_id: Id,
}

impl Default for NoiseLibrary {
    fn default() -> Self {
        Self {
            items: vec![
                builtin_noise("builtin-white", "白噪音", NoiseBuiltin::White),
                builtin_noise("builtin-pink", "粉红噪音", NoiseBuiltin::Pink),
                builtin_noise("builtin-rain", "雨声", NoiseBuiltin::Rain),
            ],
            default_id: "builtin-white".into(),
        }
    }
}

/// 拼一条内置声源：`src` 为空串、`size` 为 0。
fn builtin_noise(id: &str, name: &str, builtin: NoiseBuiltin) -> NoiseItem {
    NoiseItem {
        id: id.into(),
        name: name.into(),
        src: String::new(),
        builtin: Some(builtin),
        size: 0,
    }
}

/// 一条提醒的完整定义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    /// 提醒 id。
    pub id: Id,
    /// 提醒名称。
    pub name: String,
    /// 提醒类型。
    pub kind: ReminderKind,
    /// 启用开关。
    pub enabled: bool,
    /// 节奏模式。
    pub mode: ReminderMode,
    /// 间隔分钟数。
    pub gap: u32,
    /// 间隔的显示单位。
    #[serde(default)]
    pub gap_unit: Option<DurationUnit>,
    /// 生效时段开始。
    pub from: String,
    /// 生效时段结束。
    pub to: String,
    /// 定时时间点。
    pub times: Vec<String>,
    /// 本提醒锁屏时长数值，单位取 `lock_duration_unit`；0 表示跟随默认值。
    #[serde(default)]
    pub lock_duration: u32,
    /// 锁屏时长的显示单位。
    #[serde(default = "default_duration_unit")]
    pub lock_duration_unit: DurationUnit,
    /// 提醒标题。
    pub title: String,
    /// 正式锁屏正文。
    pub body: String,
    /// 是否显示视频。
    pub show_video: bool,
    /// 指定视频 id，或 `random`、`none`。
    pub content_video: String,
    /// 指定背景图 id，或特殊值。
    pub content_bg: String,
    /// 弹窗自动收起时长数值，单位取 `popup_hold_unit`；0 表示不收起。
    pub popup_hold: u32,
    /// 弹窗时长的显示单位。
    #[serde(default = "default_duration_unit")]
    pub popup_hold_unit: DurationUnit,
    /// 提醒时是否播放白噪音。
    #[serde(default)]
    pub noise_enabled: bool,
    /// 要播放的声源 id，`default` 表示跟随默认声源。
    #[serde(default = "default_noise_id")]
    pub noise_id: String,
}

/// 提醒未显式选择声源时的占位取值，运行时按默认声源解析。
fn default_noise_id() -> String {
    "default".to_string()
}

/// 内容库条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    /// 内容 id。
    pub id: Id,
    /// 内容类型。
    #[serde(rename = "type")]
    pub kind: LibraryKind,
    /// 标题。
    pub title: String,
    /// 封面图地址。
    pub cover: String,
    /// 视频文件地址，背景图为空串。
    pub src: String,
    /// 时长，秒。
    pub duration: u32,
    /// 角标提示文案。
    pub tip: String,
    /// 无障碍替代文本。
    pub alt: String,
}

/// 内容库的共享部分。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    /// 全部条目。
    pub items: Vec<LibraryItem>,
    /// 默认锁屏视频 id。
    pub default_video_id: Option<Id>,
}

/// 六个共享域。模板、看板、今日任务的结构由前端负责，Rust 原样透传。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedData {
    /// 上次保存的设置。
    pub config_saved: AppConfig,
    /// 已生效的设置。
    pub config_applied: AppConfig,
    /// 上次保存的提醒。
    pub reminders_saved: Vec<Reminder>,
    /// 内容库。
    pub library: Library,
    /// 模板列表，原样透传。
    pub templates: Value,
    /// 看板，只含 `lanes`、`lines`、`laneWidth`。
    pub board: Value,
    /// 今日清单，只含 `items`。
    pub today: Value,
}

/// 共享数据快照。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// 版本号，每次提交加一；未初始化时为 0。
    pub revision: u64,
    /// 是否已经写入过基准数据。
    pub initialized: bool,
    /// 数据本体；未初始化时为 `None`。
    pub data: Option<SharedData>,
}

/// 调度视图，前端据此渲染状态文字与托盘圆点。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerView {
    /// 是否处于暂停中。
    pub paused: bool,
    /// 暂停来源。
    pub pause_reason: Option<PauseSource>,
    /// 设置页的状态文字。
    pub pause_status_text: String,
    /// 托盘菜单项的状态文字。
    pub menu_pause_text: String,
    /// 每个提醒的下次触发时间戳。
    pub next_fire_at: std::collections::BTreeMap<Id, i64>,
}

/// 会话形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionKind {
    /// 没有会话。
    None,
    /// 锁屏预提醒。
    Prelock,
    /// 弹窗提醒。
    Popup,
    /// 健康锁屏。
    Lock,
}

/// 卡片类会话的显示形态。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionForm {
    /// 角落小卡。
    #[default]
    Corner,
    /// 整屏页面。
    Fullscreen,
}

/// 角落卡与整屏页共用的一张卡片数据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderCardView {
    /// 提醒类型。
    pub kind: ReminderKind,
    /// 来源提醒 id。
    pub reminder_id: Id,
    /// 提醒名称，压在封面左上角。
    pub flag: String,
    /// 封面图地址。
    pub img: String,
    /// 封面替代文本。
    pub alt: String,
    /// 卡片标题。
    pub title: String,
    /// 卡片正文，已替换 `{remaining}`。
    pub text: String,
    /// 正文上方的分类说明。
    pub kicker: String,
    /// 落点。
    pub position: PopupPosition,
    /// 倒计时秒数。
    pub countdown_sec: u32,
    /// 稍后选项。
    pub snooze: Vec<u32>,
    /// 视频缩略条数据。
    pub videos: Vec<LibraryItem>,
    /// 保留占位符的正文，预提醒页按倒计时实时替换。
    pub pre_body: String,
    /// 落点显示名。
    pub position_label: String,
    /// 停留秒数，0 表示不自动收起。
    pub hold_sec: u32,
    /// 标题字符数。
    pub title_count: u32,
    /// 卡片打开时是否播放白噪音。
    pub noise_enabled: bool,
    /// 要播放的声源 id，`default` 表示默认声源。
    pub noise_id: String,
}

/// 健康锁屏的会话数据，由 Rust 决定。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSessionView {
    /// 是否预览。
    pub preview: bool,
    /// 内容模式。
    pub mode: LockMode,
    /// 顶部小标题。
    pub kicker: String,
    /// 顶部时间文案。
    pub when: String,
    /// 主标题。
    pub title: String,
    /// 正文。
    pub body: String,
    /// 封面图地址。
    pub img: String,
    /// 背景图地址。
    pub bg: String,
    /// 背景替代文本。
    pub alt: String,
    /// 媒体标题。
    pub media_title: String,
    /// 本次休息总时长，秒。
    pub duration_sec: u32,
    /// 已休息时长，秒。
    pub elapsed_sec: u32,
    /// 计时是否运行。
    pub playing: bool,
    /// 是否已进入完成层。
    pub complete: bool,
    /// 完成层标题。
    pub complete_title: String,
    /// 完成层正文。
    pub complete_text: String,
    /// 完成层自动关闭剩余秒数。
    pub auto_close_left: u32,
    /// 底部退出提示。
    pub exit_hint: String,
    /// 退出按钮文字。
    pub exit_button_text: String,
    /// 可选视频。
    pub videos: Vec<LibraryItem>,
    /// 视频总时长，秒。
    pub video_duration: u32,
    /// 当前视频是否有真实文件。
    pub video_has_file: bool,
    /// 是否舞台全屏。
    pub stage_fullscreen: bool,
    /// 退出方式，供锁屏窗口判断点击与热键。
    pub exit_method: ExitMethod,
    /// 休息开始提示音开关。
    pub cue_start: bool,
    /// 休息结束提示音开关。
    pub cue_end: bool,
    /// 音量，0–100。
    pub volume: u8,
    /// 提示音音量，0–100。
    pub cue_volume: u8,
    /// 锁屏时是否播放白噪音。
    pub noise_enabled: bool,
    /// 要播放的声源 id，`default` 表示默认声源。
    pub noise_id: String,
}

/// 锁屏内容模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LockMode {
    /// 视频。
    Video,
    /// 背景图。
    Image,
}

/// 当前会话。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    /// 会话形态。
    pub kind: SessionKind,
    /// 卡片显示形态。
    pub form: SessionForm,
    /// 是否预览。
    pub preview: bool,
    /// 卡片数据。
    pub card: Option<ReminderCardView>,
    /// 锁屏数据。
    pub lock: Option<LockSessionView>,
    /// 提醒是否暂停中。
    pub paused: bool,
    /// 全部白噪音声源，由应用层注入。
    #[serde(default)]
    pub noises: Vec<NoiseItem>,
    /// 默认声源 id，由应用层注入。
    #[serde(default)]
    pub noise_default_id: Id,
}

impl Default for SessionView {
    fn default() -> Self {
        Self {
            kind: SessionKind::None,
            form: SessionForm::Corner,
            preview: false,
            card: None,
            lock: None,
            paused: false,
            noises: Vec::new(),
            noise_default_id: String::new(),
        }
    }
}

/// 打开会话的请求。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRequest {
    /// 要打开的会话形态。
    pub kind: SessionKind,
    /// 卡片显示形态，省略时整屏。
    #[serde(default)]
    pub form: Option<SessionForm>,
    /// 直接给一条提醒（提醒管理里的预览用）。
    #[serde(default)]
    pub reminder: Option<Reminder>,
    /// 按 id 取提醒。
    #[serde(default)]
    pub reminder_id: Option<Id>,
    /// 内容库条目 id，用于试播。
    #[serde(default)]
    pub item_id: Option<Id>,
}

/// 单条提示条。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastItem {
    /// 提示条 id。
    pub id: String,
    /// 语义色。
    pub kind: ToastKind,
    /// 标题。
    pub title: String,
    /// 正文。
    pub body: String,
    /// 是否延长显示。
    pub sticky: bool,
    /// 按钮文案。
    pub action_label: Option<String>,
    /// 按钮要执行的命令。
    #[serde(default)]
    pub action_act: Option<String>,
    /// 命令入参。
    #[serde(default)]
    pub action_args: Option<Value>,
}

/// 推一条提示条的入参。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastConfig {
    /// 语义色，省略为成功。
    #[serde(default)]
    pub kind: Option<ToastKind>,
    /// 标题。
    pub title: String,
    /// 正文。
    #[serde(default)]
    pub body: Option<String>,
    /// 是否延长显示。
    #[serde(default)]
    pub sticky: Option<bool>,
    /// 按钮文案。
    #[serde(default)]
    pub action_label: Option<String>,
    /// 按钮要执行的命令。
    #[serde(default)]
    pub action_act: Option<String>,
    /// 命令入参。
    #[serde(default)]
    pub action_args: Option<Value>,
}

/// 窗口几何与状态，供真机用例断言。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    /// 是否可见。
    pub visible: bool,
    /// 是否聚焦。
    pub focused: bool,
    /// 是否最大化。
    pub maximized: bool,
    /// 左上角坐标。
    pub position: [i32; 2],
    /// 宽高。
    pub size: [u32; 2],
}

/// 托盘对外状态，供真机用例断言。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayState {
    /// 圆点状态。
    pub dot_state: TrayDotState,
    /// 菜单项文字。
    pub pause_text: String,
    /// 图标风格。
    pub tray_style: TrayStyle,
    /// 托盘图标是否已经建立；真机用例用它确认托盘存在。
    pub present: bool,
}

/// 命令失败的统一形状，前端按 `ok === false` 识别。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    /// 恒为 `false`。
    pub ok: bool,
    /// 机器可读的错误码。
    pub code: String,
    /// 可直接展示的中文消息。
    pub message: String,
    /// 版本冲突时的最新快照。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stale: Option<Box<Snapshot>>,
}
