//! 设置中心规则：三份设置副本的语义、取值写入与夹取、热键校验、稍后选项
//! 增删、重置范围与配置导出/导入。
//!
//! 对应需求 02 的 5.2 规则清单（R02-02 至 R02-18）。规则函数只读写调用方传入的
//! 设置与提醒副本，不读时钟、不碰文件、不依赖 tauri；广播、提示条与重排提醒
//! 由命令层执行。所有数量上限集中写成常量，避免界面层另抄一份。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::clock::parse_hhmm;
use crate::domain::error::DomainError;
use crate::domain::model::{
    AppConfig, ExitMethod, Lang, PopupPosition, Reminder, ThemeMode, TrayStyle,
};
use crate::domain::reminder;

/// 规则函数的统一返回类型。
pub type DomainResult<T> = Result<T, DomainError>;

/// 休息时长的下限（分钟），需求 R02-13。
pub const MIN_DURATION_MINUTES: u32 = 1;
/// 休息时长的上限（分钟），需求 R02-13。
pub const MAX_DURATION_MINUTES: u32 = 180;
/// 休息时长默认值（分钟）。
pub const DEFAULT_DURATION_MINUTES: u32 = 20;
/// 音量下限（百分比）。
pub const MIN_VOLUME: u8 = 0;
/// 音量上限（百分比）。
pub const MAX_VOLUME: u8 = 100;
/// 音量滑杆步长（百分比），需求 R02-13 / R02-14。
pub const VOLUME_STEP: u8 = 5;
/// 单个稍后选项的下限（分钟），需求 R02-15。
pub const MIN_SNOOZE_MINUTES: u32 = 1;
/// 单个稍后选项的上限（分钟），需求 R02-15。
pub const MAX_SNOOZE_MINUTES: u32 = 120;
/// 稍后选项最多几个，需求 R02-15。
pub const MAX_SNOOZE_OPTIONS: usize = 6;
/// 稍后选项最少保留几个，需求 R02-15。
pub const MIN_SNOOZE_OPTIONS: usize = 1;
/// 「恢复默认」回到的稍后选项，需求 R02-15。
pub const DEFAULT_SNOOZE: [u32; 5] = [1, 3, 5, 10, 15];
/// 添加选项时优先挑选的候选分钟数。
pub const SNOOZE_POOL: [u32; 12] = [1, 3, 5, 10, 15, 20, 25, 30, 45, 60, 90, 120];
/// 候选池用尽时，在末项基础上递增的分钟数。
const SNOOZE_FALLBACK_STEP: u32 = 5;
/// 看板分组行数下限，需求 R02-06。
pub const MIN_BOARD_LINES: u8 = 1;
/// 看板分组行数上限。
pub const MAX_BOARD_LINES: u8 = 3;
/// 热键合法组合必须包含的修饰键，需求 R02-09。
pub const HOTKEY_MODIFIERS: [&str; 3] = ["Ctrl", "Alt", "Shift"];

/// 五个布尔开关的设置键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagKey {
    /// 开机自启。
    AutoStart,
    /// 启动后仅在托盘运行，依赖开机自启。
    TrayOnly,
    /// 按时段自动暂停。
    PauseWindow,
    /// 休息开始提示音。
    CueStart,
    /// 休息结束提示音。
    CueEnd,
}

/// 四组全局热键的设置键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKey {
    /// 立即开始锁屏。
    Lock,
    /// 暂停全部提醒。
    Pause,
    /// 打开计划看板。
    Board,
    /// 打开今日任务。
    Task,
}

/// 一次设置取值写入的载荷；命令层把 JSON 参数收窄成这里的一项。
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    /// 界面语言。
    Lang(Lang),
    /// 配色模式，即时生效。
    ThemeMode(ThemeMode),
    /// 托盘图标风格。
    TrayStyle(TrayStyle),
    /// 弹窗落点，即时生效。
    Position(PopupPosition),
    /// 健康锁屏退出方式。
    ExitMethod(ExitMethod),
    /// 暂停时段开始 `HH:MM`。
    PauseFrom(String),
    /// 暂停时段结束 `HH:MM`。
    PauseTo(String),
    /// 休息时长，分钟；越界时夹取。
    Duration(i64),
    /// 视频音量，百分比；夹取并吸附到 5 的倍数。
    Volume(i64),
    /// 提示音音量，百分比；夹取并吸附到 5 的倍数。
    CueVolume(i64),
    /// 默认锁屏视频 id，即时生效。
    VideoId(String),
}

/// 判断 `HH:MM` 时段格式；复用时钟模块的解析，避免第二套格式判断。
pub fn is_hhmm(text: &str) -> bool {
    parse_hhmm(text).is_some()
}

/// 要求文本是完整的 `HH:MM`，否则返回 `invalid-time`。
fn ensure_time(text: &str) -> DomainResult<()> {
    if is_hhmm(text) {
        Ok(())
    } else {
        Err(DomainError::new(
            "invalid-time",
            "请填完整的暂停时段，格式为 HH:MM，例如 22:00",
        ))
    }
}

/// 把音量夹到 0–100 并吸附到步长 5 的最近倍数，需求 R02-13 / R02-14。
pub fn snap_volume(raw: i64) -> u8 {
    let step = i64::from(VOLUME_STEP);
    let clamped = raw.clamp(i64::from(MIN_VOLUME), i64::from(MAX_VOLUME));
    let snapped = (clamped + step / 2) / step * step;
    snapped.clamp(i64::from(MIN_VOLUME), i64::from(MAX_VOLUME)) as u8
}

/// 反转一个布尔开关。
///
/// 需求 R02-07 要求关掉「开机自启」时级联关掉「启动后仅在托盘运行」；
/// 级联与开启校验都在 [`set_flag`] 里，界面只负责把它置灰。
pub fn toggle_flag(config: &mut AppConfig, key: FlagKey) {
    let next = !flag_of(config, key);
    set_flag(config, key, next);
}

/// 把布尔开关写成指定值；取值命令直接写 `true`/`false` 时用它。
///
/// 两个启动项有依赖关系（需求 R02-07）：
/// - 关掉「开机自启」时「启动后仅在托盘运行」一起关掉；
/// - 开机自启关着时不允许打开「启动后仅在托盘运行」，写 `true` 也落在 `false`。
pub fn set_flag(config: &mut AppConfig, key: FlagKey, value: bool) {
    match key {
        FlagKey::AutoStart => {
            config.auto_start = value;
            if !value {
                config.tray_only = false;
            }
        }
        FlagKey::TrayOnly => config.tray_only = value && config.auto_start,
        FlagKey::PauseWindow => config.pause_window = value,
        FlagKey::CueStart => config.cue_start = value,
        FlagKey::CueEnd => config.cue_end = value,
    }
}

/// 读一个布尔开关的当前值。
fn flag_of(config: &AppConfig, key: FlagKey) -> bool {
    match key {
        FlagKey::AutoStart => config.auto_start,
        FlagKey::TrayOnly => config.tray_only,
        FlagKey::PauseWindow => config.pause_window,
        FlagKey::CueStart => config.cue_start,
        FlagKey::CueEnd => config.cue_end,
    }
}

/// 校验一组热键：至少两个按键，且必须含 Ctrl / Alt / Shift 之一。
///
/// 需求 R02-09 与 5.1 的「立即开始锁屏」一行；原型额外接受 Meta，
/// 这里按需求文档收窄为三选一。
pub fn validate_hotkey(parts: &[String]) -> DomainResult<()> {
    if parts.len() < 2 {
        return Err(DomainError::new(
            "hotkey-too-short",
            "热键至少需要一个修饰键和一个普通键",
        ));
    }
    if parts.iter().any(|part| part.trim().is_empty()) {
        return Err(DomainError::new("hotkey-empty", "热键包含空按键"));
    }
    if !parts
        .iter()
        .any(|part| HOTKEY_MODIFIERS.contains(&part.as_str()))
    {
        return Err(DomainError::new(
            "hotkey-modifier",
            "需要组合键：至少包含 Ctrl、Alt、Shift 中的一项",
        ));
    }
    Ok(())
}

/// 写入一组热键；校验通过后整组替换，需求 R02-09。
pub fn set_hotkey(config: &mut AppConfig, key: HotkeyKey, parts: &[String]) -> DomainResult<()> {
    validate_hotkey(parts)?;
    let target = match key {
        HotkeyKey::Lock => &mut config.lock_hotkey,
        HotkeyKey::Pause => &mut config.pause_hotkey,
        HotkeyKey::Board => &mut config.board_hotkey,
        HotkeyKey::Task => &mut config.task_hotkey,
    };
    *target = parts.to_vec();
    Ok(())
}

/// 写入一个设置取值。
///
/// 只改编辑中的副本；配色、弹窗位置与默认锁屏视频属于即时生效项，同时写进
/// 已生效副本（需求 R02-04 的「试穿」语义）。数值类字段一律夹取，不报错；
/// 时段格式不合法时返回 `invalid-time`，由界面提示「请填完整的暂停时段」。
pub fn write_value(
    draft: &mut AppConfig,
    applied: &mut AppConfig,
    value: SettingValue,
) -> DomainResult<()> {
    match value {
        SettingValue::Lang(lang) => draft.lang = lang,
        SettingValue::ThemeMode(mode) => {
            draft.theme_mode = mode;
            applied.theme_mode = mode;
        }
        SettingValue::TrayStyle(style) => draft.tray_style = style,
        SettingValue::Position(position) => {
            draft.position = position;
            applied.position = position;
        }
        SettingValue::ExitMethod(method) => draft.exit_method = method,
        SettingValue::PauseFrom(text) => {
            ensure_time(&text)?;
            draft.pause_from = text;
        }
        SettingValue::PauseTo(text) => {
            ensure_time(&text)?;
            draft.pause_to = text;
        }
        SettingValue::Duration(raw) => {
            draft.duration =
                raw.clamp(i64::from(MIN_DURATION_MINUTES), i64::from(MAX_DURATION_MINUTES)) as u32;
        }
        SettingValue::Volume(raw) => draft.volume = snap_volume(raw),
        SettingValue::CueVolume(raw) => draft.cue_volume = snap_volume(raw),
        SettingValue::VideoId(id) => {
            draft.video_id = id.clone();
            applied.video_id = id;
        }
    }
    Ok(())
}

/// 稍后选项的重置值。
pub fn default_snooze() -> Vec<u32> {
    DEFAULT_SNOOZE.to_vec()
}

/// 添加一个稍后选项：先补候选池里没用过的分钟数，池用尽时取末项 +5。
///
/// # Errors
/// 已经有 [`MAX_SNOOZE_OPTIONS`] 个选项时返回 `snooze-full`，需求 R02-15。
pub fn snooze_add(config: &mut AppConfig) -> DomainResult<()> {
    if config.snooze.len() >= MAX_SNOOZE_OPTIONS {
        return Err(DomainError::new(
            "snooze-full",
            "最多 6 个选项，先删掉一个再添加",
        ));
    }
    let next = SNOOZE_POOL
        .iter()
        .copied()
        .find(|value| !config.snooze.contains(value))
        .unwrap_or_else(|| {
            (config.snooze.last().copied().unwrap_or(0) + SNOOZE_FALLBACK_STEP)
                .min(MAX_SNOOZE_MINUTES)
        });
    config.snooze.push(next);
    config.snooze.sort_unstable();
    Ok(())
}

/// 删除一个稍后选项。
///
/// # Errors
/// 下标越界返回 `snooze-index`；只剩一个时返回 `snooze-last`，需求 R02-15。
pub fn snooze_remove(config: &mut AppConfig, index: usize) -> DomainResult<()> {
    if index >= config.snooze.len() {
        return Err(DomainError::new("snooze-index", "稍后选项不存在"));
    }
    if config.snooze.len() <= MIN_SNOOZE_OPTIONS {
        return Err(DomainError::new(
            "snooze-last",
            "至少保留一个选项，可以改成更小的分钟数",
        ));
    }
    config.snooze.remove(index);
    Ok(())
}

/// 改写一个稍后选项的分钟数；夹到 1–120，需求 R02-15。
///
/// # Errors
/// 下标越界返回 `snooze-index`。
pub fn snooze_set(config: &mut AppConfig, index: usize, minutes: i64) -> DomainResult<()> {
    if index >= config.snooze.len() {
        return Err(DomainError::new("snooze-index", "稍后选项不存在"));
    }
    config.snooze[index] = minutes.clamp(
        i64::from(MIN_SNOOZE_MINUTES),
        i64::from(MAX_SNOOZE_MINUTES),
    ) as u32;
    Ok(())
}

/// 恢复默认稍后选项：1 / 3 / 5 / 10 / 15 分钟，需求 R02-15。
pub fn snooze_reset(config: &mut AppConfig) {
    config.snooze = default_snooze();
}

/// 把默认锁屏视频同步到三份设置副本，需求 R04-07。
///
/// 绑定属于即时生效：三份副本一起改，保存设置时不会把刚换的视频覆盖回去。
pub fn sync_video_id(
    saved: &mut AppConfig,
    draft: &mut AppConfig,
    applied: &mut AppConfig,
    id: &str,
) {
    saved.video_id = id.to_string();
    draft.video_id = id.to_string();
    applied.video_id = id.to_string();
}

/// 是否存在未保存改动。
///
/// 只看设置取值与提醒列表（需求 R02-02）；内容库、模板、看板与今日清单不计入。
pub fn is_dirty(
    draft: &AppConfig,
    saved: &AppConfig,
    reminders: &[Reminder],
    reminders_saved: &[Reminder],
) -> bool {
    draft != saved || reminders != reminders_saved
}

/// 保存：草稿记为上次保存的那份，并立刻生效；提醒草稿记为保存快照，需求 R02-04。
pub fn save(
    draft: &AppConfig,
    saved: &mut AppConfig,
    applied: &mut AppConfig,
    reminders: &[Reminder],
    reminders_saved: &mut Vec<Reminder>,
) {
    *saved = draft.clone();
    *applied = draft.clone();
    *reminders_saved = reminders.to_vec();
}

/// 应用：立刻生效，但不改上次保存的那份，未保存标记保留，需求 R02-05。
pub fn apply(draft: &AppConfig, applied: &mut AppConfig) {
    *applied = draft.clone();
}

/// 取消后需要额外写回界面状态的东西。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelOutcome {
    /// 需要写回看板的分组行数，需求 R02-06。
    pub board_lines: u8,
}

/// 取消：读回上次保存的那份，范围含设置取值、开关、分组行数与提醒列表。
///
/// 模板、内容库标题与看板任务不在 `AppConfig` 与提醒列表里，按需求 5.4 的说明
/// 不纳入还原（交付说明里会注明这条待确认项）。
pub fn cancel(
    saved: &AppConfig,
    draft: &mut AppConfig,
    applied: &mut AppConfig,
    reminders_saved: &[Reminder],
    reminders: &mut Vec<Reminder>,
) -> CancelOutcome {
    *draft = saved.clone();
    *applied = saved.clone();
    *reminders = reminders_saved.to_vec();
    CancelOutcome {
        board_lines: saved.board_lines,
    }
}

/// 重置全部配置：设置、提醒列表恢复出厂默认，需求 R02-17。
///
/// 模板由模板模块按 `baseline_reminders` 的同一份基准重置；看板分组与任务、
/// 今日清单、内容库标题保持原样，因此这里不返回也不改写它们。
pub fn reset(
    defaults: &AppConfig,
    baseline_reminders: &[Reminder],
    saved: &mut AppConfig,
    draft: &mut AppConfig,
    applied: &mut AppConfig,
    reminders: &mut Vec<Reminder>,
    reminders_saved: &mut Vec<Reminder>,
) {
    *saved = defaults.clone();
    *draft = defaults.clone();
    *applied = defaults.clone();
    *reminders = baseline_reminders.to_vec();
    *reminders_saved = baseline_reminders.to_vec();
}

/// 导出配置的数据形状；需求 R02-18 要求含设置、开关、提醒、模板、今日任务与看板。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsExport {
    /// 设置取值（含全部开关）。
    pub config: AppConfig,
    /// 提醒列表。
    pub reminders: Vec<Reminder>,
    /// 模板，原样透传。
    #[serde(default)]
    pub templates: Value,
    /// 今日清单，原样透传。
    #[serde(default)]
    pub today: Value,
    /// 看板，原样透传。
    #[serde(default)]
    pub board: Value,
}

/// 把整份配置整理成可复制的 JSON 文本。
///
/// # Errors
/// 序列化失败时返回 `export-failed`（正常数据结构不会发生）。
pub fn export_text(
    config: &AppConfig,
    reminders: &[Reminder],
    templates: &Value,
    today: &Value,
    board: &Value,
) -> DomainResult<String> {
    let payload = SettingsExport {
        config: config.clone(),
        reminders: reminders.to_vec(),
        templates: templates.clone(),
        today: today.clone(),
        board: board.clone(),
    };
    serde_json::to_string_pretty(&payload)
        .map_err(|error| DomainError::new("export-failed", format!("配置导出失败：{error}")))
}

/// 解析导入文本，并把数值与提醒整形到合法范围。
///
/// # Errors
/// 文本不是合法 JSON 或字段缺失时返回 `invalid-import`；整形后仍有非法
/// 热键、时段或提醒时返回对应业务错误，不静默改值。
pub fn parse_import(text: &str) -> DomainResult<SettingsExport> {
    let mut payload: SettingsExport = serde_json::from_str(text)
        .map_err(|error| DomainError::new("invalid-import", format!("配置文本无法解析：{error}")))?;
    normalize_config(&mut payload.config);
    for reminder in &mut payload.reminders {
        reminder::normalize(reminder);
    }
    validate_config(&payload.config)?;
    for reminder in &payload.reminders {
        reminder::validate(reminder)?;
    }
    Ok(payload)
}

/// 把设置里的数值字段整形到合法范围。
pub fn normalize_config(config: &mut AppConfig) {
    config.duration = config
        .duration
        .clamp(MIN_DURATION_MINUTES, MAX_DURATION_MINUTES);
    config.volume = snap_volume(i64::from(config.volume));
    config.cue_volume = snap_volume(i64::from(config.cue_volume));
    config.board_lines = config.board_lines.clamp(MIN_BOARD_LINES, MAX_BOARD_LINES);
    config.snooze = normalized_snooze(&config.snooze);
}

/// 排序、去重、夹取并截断稍后选项；为空时回到默认值。
fn normalized_snooze(values: &[u32]) -> Vec<u32> {
    let mut list: Vec<u32> = values
        .iter()
        .copied()
        .map(|value| value.clamp(MIN_SNOOZE_MINUTES, MAX_SNOOZE_MINUTES))
        .collect();
    list.sort_unstable();
    list.dedup();
    list.truncate(MAX_SNOOZE_OPTIONS);
    if list.is_empty() {
        list = default_snooze();
    }
    list
}

/// 校验设置是否满足全部取值范围与格式约束。
///
/// # Errors
/// 返回第一个不合法的字段，业务码见各分支。
pub fn validate_config(config: &AppConfig) -> DomainResult<()> {
    if !(MIN_DURATION_MINUTES..=MAX_DURATION_MINUTES).contains(&config.duration) {
        return Err(DomainError::new(
            "duration-out-of-range",
            "休息时长需在 1 到 180 分钟之间",
        ));
    }
    if !config.volume.is_multiple_of(VOLUME_STEP)
        || !config.cue_volume.is_multiple_of(VOLUME_STEP)
    {
        return Err(DomainError::new(
            "volume-step",
            "音量需为 0 到 100 之间、步长 5 的数值",
        ));
    }
    if !is_hhmm(&config.pause_from) || !is_hhmm(&config.pause_to) {
        return Err(DomainError::new(
            "invalid-time",
            "暂停时段需为 HH:MM 格式，例如 22:00",
        ));
    }
    if config.snooze.len() < MIN_SNOOZE_OPTIONS || config.snooze.len() > MAX_SNOOZE_OPTIONS {
        return Err(DomainError::new(
            "snooze-count",
            "稍后选项需保留 1 到 6 个",
        ));
    }
    let mut sorted = config.snooze.clone();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted != config.snooze
        || config
            .snooze
            .iter()
            .any(|value| !(MIN_SNOOZE_MINUTES..=MAX_SNOOZE_MINUTES).contains(value))
    {
        return Err(DomainError::new(
            "snooze-invalid",
            "稍后选项需为 1 到 120 分钟的升序不重复数值",
        ));
    }
    if !(MIN_BOARD_LINES..=MAX_BOARD_LINES).contains(&config.board_lines) {
        return Err(DomainError::new(
            "board-lines",
            "看板分组行数需为 1 到 3",
        ));
    }
    if config.tray_only && !config.auto_start {
        return Err(DomainError::new(
            "tray-only-requires-autostart",
            "「启动后仅在托盘运行」需要先开启「开机自启」",
        ));
    }
    validate_hotkey(&config.lock_hotkey)?;
    validate_hotkey(&config.pause_hotkey)?;
    validate_hotkey(&config.board_hotkey)?;
    validate_hotkey(&config.task_hotkey)?;
    Ok(())
}
