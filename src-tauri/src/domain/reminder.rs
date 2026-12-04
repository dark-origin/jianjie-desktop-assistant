//! 提醒管理规则：默认值、间隔与提前时间的单位换算、时段、类型不可改、
//! 时间点、标题长度、剩余时间占位符与删除保护。
//!
//! 对应需求 03 的 5.2 规则清单（R03-03 至 R03-20）。规则函数只改写调用方传入的
//! `Reminder` 或列表，不读时钟、不碰文件；广播与选中项由命令层负责。

use crate::domain::error::DomainError;
use crate::domain::model::{DurationUnit, Id, PopupPosition, Reminder, ReminderKind, ReminderMode};
use crate::domain::pick::RANDOM_CONTENT;
use crate::domain::settings::{DomainResult, MAX_DURATION_MINUTES, is_hhmm};

/// 间隔分钟数下限，需求 R03-06。
pub const MIN_GAP_MINUTES: u32 = 5;
/// 间隔分钟数上限，需求 R03-06。
pub const MAX_GAP_MINUTES: u32 = 180;
/// 提前时间上限（秒），需求 R03-10。
pub const MAX_ADVANCE_SEC: u32 = 3600;
/// 提醒标题最多几个字，需求 R03-14。
pub const MAX_TITLE_CHARS: usize = 48;
/// 预提醒正文里可插入的剩余时间占位符，需求 R03-15。
pub const REMAINING_VAR: &str = "{remaining}";
/// 弹窗时长上限（秒）；0 表示不自动收起。
pub const MAX_POPUP_HOLD_SEC: u32 = 3600;
/// 弹窗时长默认值（秒）。
pub const DEFAULT_POPUP_HOLD: u32 = 30;
/// 间隔提醒默认生效时段开始。
pub const DEFAULT_INTERVAL_FROM: &str = "09:00";
/// 间隔提醒默认生效时段结束。
pub const DEFAULT_INTERVAL_TO: &str = "18:00";
/// 新增时间点的默认值。
pub const DEFAULT_TIME_POINT: &str = "12:00";

/// 一条提醒里可写入的字段；命令层把 JSON 参数收窄成这里的一项。
#[derive(Debug, Clone, PartialEq)]
pub enum ReminderField {
    /// 名称。
    Name(String),
    /// 标题。
    Title(String),
    /// 正式正文。
    Body(String),
    /// 间隔输入值，单位取当前 `gap_unit`。
    Gap(u32),
    /// 间隔显示单位。
    GapUnit(DurationUnit),
    /// 本提醒锁屏时长输入值，单位取 `lock_duration_unit`。
    LockDuration(u32),
    /// 锁屏时长的显示单位。
    LockDurationUnit(DurationUnit),

    /// 生效时段开始。
    From(String),
    /// 生效时段结束。
    To(String),
    /// 弹窗时长输入值，单位取 `popup_hold_unit`。
    PopupHold(u32),
    /// 弹窗时长的显示单位。
    PopupHoldUnit(DurationUnit),
    /// 提醒时是否播放白噪音。
    NoiseEnabled(bool),
    /// 白噪音声源 id，`default` 表示跟随默认声源。
    NoiseId(String),
    /// 弹窗卡片的落点；空串表示跟随设置里的全局位置。
    Position(String),
    /// 弹出内容 · 背景图。
    ContentBg(String),
    /// 提醒类型；需求 R03-03 规定新增后不可改，写入时返回错误。
    Kind(ReminderKind),
}

/// 可切换显示单位的时长字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationField {
    /// 间隔。
    Gap,
}

/// 新建一条提醒，填入需求 03 规定的默认值。
///
/// 锁屏提醒默认每 60 分钟、锁屏时长跟随默认；弹窗提醒默认每 45 分钟。
pub fn create(id: Id, kind: ReminderKind) -> Reminder {
    let (name, gap, title, body, times) = match kind {
        ReminderKind::Lock => (
            "新锁屏提醒",
            60,
            "该休息了",
            "离开屏幕，活动一下肩颈和眼睛。",
            vec![DEFAULT_TIME_POINT.to_string()],
        ),
        ReminderKind::Popup => (
            "新提醒",
            45,
            "休息一下",
            "起身活动两分钟，再回到屏幕前。",
            vec!["10:00".to_string()],
        ),
    };
    Reminder {
        id,
        name: name.to_string(),
        kind,
        enabled: true,
        mode: ReminderMode::Interval,
        gap,
        gap_unit: Some(DurationUnit::Min),
        from: DEFAULT_INTERVAL_FROM.to_string(),
        to: DEFAULT_INTERVAL_TO.to_string(),
        times,
        lock_duration: 0,
        lock_duration_unit: DurationUnit::Min,
        title: title.to_string(),
        body: body.to_string(),
        content_bg: RANDOM_CONTENT.to_string(),
        popup_hold: DEFAULT_POPUP_HOLD,
        popup_hold_unit: DurationUnit::Min,
        noise_enabled: false,
        noise_id: "default".to_string(),
        position: None,
    }
}

/// 把前端传来的位置取值转成枚举；空串在调用处已处理。
fn parse_position_text(value: &str) -> DomainResult<PopupPosition> {
    match value {
        "bottomRight" => Ok(PopupPosition::BottomRight),
        "bottomLeft" => Ok(PopupPosition::BottomLeft),
        "topRight" => Ok(PopupPosition::TopRight),
        "topLeft" => Ok(PopupPosition::TopLeft),
        "center" => Ok(PopupPosition::Center),
        other => Err(DomainError::new("position", format!("未知弹窗位置：{other}"))),
    }
}

/// 按 id 查提醒。
pub fn find<'a>(list: &'a [Reminder], id: &str) -> Option<&'a Reminder> {
    list.iter().find(|reminder| reminder.id == id)
}

/// 按 id 查提醒的可变引用。
pub fn find_mut<'a>(list: &'a mut [Reminder], id: &str) -> Option<&'a mut Reminder> {
    list.iter_mut().find(|reminder| reminder.id == id)
}

/// 写入提醒的一个字段。
///
/// 数值字段按当前显示单位换算并夹取；时段不合法、弹窗时长不在选项内、
/// 试图改类型时返回业务错误，由界面提示。
pub fn set_field(reminder: &mut Reminder, field: ReminderField) -> DomainResult<()> {
    match field {
        ReminderField::Name(value) => reminder.name = value,
        ReminderField::Title(value) => set_title(reminder, &value),
        ReminderField::Body(value) => reminder.body = value,
        ReminderField::Gap(raw) => set_gap_input(reminder, raw),
        ReminderField::GapUnit(unit) => set_unit(reminder, DurationField::Gap, unit),
        ReminderField::LockDuration(raw) => {
            reminder.lock_duration = raw.clamp(0, MAX_DURATION_MINUTES)
        }
        ReminderField::From(text) => {
            ensure_time(&text)?;
            reminder.from = text;
        }
        ReminderField::To(text) => {
            ensure_time(&text)?;
            reminder.to = text;
        }
        ReminderField::PopupHold(raw) => set_popup_hold_input(reminder, raw),
        ReminderField::PopupHoldUnit(unit) => reminder.popup_hold_unit = unit,
        ReminderField::LockDurationUnit(unit) => reminder.lock_duration_unit = unit,
        ReminderField::NoiseEnabled(on) => reminder.noise_enabled = on,
        ReminderField::Position(value) => {
            reminder.position = if value.is_empty() {
                None
            } else {
                Some(parse_position_text(&value)?)
            };
        }
        ReminderField::NoiseId(id) => {
            // 「默认不播放」用空 id + 关开关表达；随机播放是独立特殊值。
            if id == crate::domain::pick::NOISE_RANDOM {
                reminder.noise_enabled = true;
                reminder.noise_id = crate::domain::pick::NOISE_RANDOM.to_string();
            } else if id.is_empty() || id == "default" {
                reminder.noise_enabled = false;
                reminder.noise_id = "default".to_string();
            } else {
                reminder.noise_enabled = true;
                reminder.noise_id = id;
            }
        }
        ReminderField::ContentBg(value) => {
            reminder.content_bg = if value.is_empty() {
                RANDOM_CONTENT.to_string()
            } else {
                value
            };
        }
        ReminderField::Kind(_) => {
            return Err(DomainError::new(
                "kind-immutable",
                "提醒类型在新增时决定，之后不能修改",
            ));
        }
    }
    Ok(())
}

/// 要求文本是完整的 `HH:MM`。
fn ensure_time(text: &str) -> DomainResult<()> {
    if is_hhmm(text) {
        Ok(())
    } else {
        Err(DomainError::new(
            "invalid-time",
            "时间点需为 HH:MM 格式，例如 12:00",
        ))
    }
}

/// 把输入值按当前间隔单位换算成分钟。
fn gap_minutes(unit: DurationUnit, raw: u32) -> i64 {
    match unit {
        DurationUnit::Sec => (f64::from(raw) / 60.0).round() as i64,
        DurationUnit::Min => i64::from(raw),
        DurationUnit::Hour => i64::from(raw) * 60,
    }
}

/// 写入间隔输入值：换算成分钟后夹到 5–180，需求 R03-06。
pub fn set_gap_input(reminder: &mut Reminder, raw: u32) {
    let unit = reminder.gap_unit.unwrap_or(DurationUnit::Min);
    reminder.gap =
        gap_minutes(unit, raw).clamp(i64::from(MIN_GAP_MINUTES), i64::from(MAX_GAP_MINUTES)) as u32;
}

/// 把输入值按单位换算成秒。
fn secs_of(unit: DurationUnit, raw: u32) -> i64 {
    match unit {
        DurationUnit::Sec => i64::from(raw),
        DurationUnit::Min => i64::from(raw) * 60,
        DurationUnit::Hour => i64::from(raw) * 3600,
    }
}

/// 写入本提醒锁屏时长：按单位换算成分钟后夹到 0–180；0 表示跟随默认值。
pub fn set_lock_duration_input(reminder: &mut Reminder, raw: u32) {
    let unit = reminder.lock_duration_unit;
    let minutes = match unit {
        DurationUnit::Sec => (i64::from(raw) as f64 / 60.0).round() as i64,
        DurationUnit::Min => i64::from(raw),
        DurationUnit::Hour => i64::from(raw) * 60,
    };
    reminder.lock_duration = minutes.clamp(0, i64::from(MAX_DURATION_MINUTES)) as u32;
}

/// 写入弹窗时长：按单位换算成秒后夹到 0–3600；0 表示不自动收起。
pub fn set_popup_hold_input(reminder: &mut Reminder, raw: u32) {
    let secs = secs_of(reminder.popup_hold_unit, raw);
    reminder.popup_hold = secs.clamp(0, i64::from(MAX_POPUP_HOLD_SEC)) as u32;
}

/// 切换显示单位；选小时但当前值除不尽时回落到分钟，避免「每 0.75 小时」。
pub fn set_unit(reminder: &mut Reminder, field: DurationField, unit: DurationUnit) {
    let (base, step) = match field {
        DurationField::Gap => (reminder.gap, 60),
    };
    let next = if unit == DurationUnit::Hour && base % step != 0 {
        DurationUnit::Min
    } else {
        unit
    };
    match field {
        DurationField::Gap => reminder.gap_unit = Some(next),
    }
}

/// 切换提醒方式：定时提醒清空生效时段，切回间隔提醒时补默认 09:00–18:00。
pub fn set_mode(reminder: &mut Reminder, mode: ReminderMode) {
    reminder.mode = mode;
    match mode {
        ReminderMode::Interval => {
            if !is_hhmm(&reminder.from) {
                reminder.from = DEFAULT_INTERVAL_FROM.to_string();
            }
            if !is_hhmm(&reminder.to) {
                reminder.to = DEFAULT_INTERVAL_TO.to_string();
            }
        }
        ReminderMode::Fixed => {
            reminder.from.clear();
            reminder.to.clear();
        }
    }
}

/// 追加一组默认时间点 12:00，返回新下标，需求 R03-08。
pub fn add_time(reminder: &mut Reminder) -> usize {
    reminder.times.push(DEFAULT_TIME_POINT.to_string());
    reminder.times.len() - 1
}

/// 删除一组时间点；最后一组也可以删，删完由界面显示提示文字，需求 R03-08 / R03-09。
///
/// # Errors
/// 下标越界返回 `time-index`。
pub fn remove_time(reminder: &mut Reminder, index: usize) -> DomainResult<()> {
    if index >= reminder.times.len() {
        return Err(DomainError::new("time-index", "时间点不存在"));
    }
    reminder.times.remove(index);
    Ok(())
}

/// 改写一组时间点，需求 R03-08。
///
/// # Errors
/// 下标越界返回 `time-index`，格式不合法返回 `invalid-time`。
pub fn set_time(reminder: &mut Reminder, index: usize, value: &str) -> DomainResult<()> {
    if index >= reminder.times.len() {
        return Err(DomainError::new("time-index", "时间点不存在"));
    }
    ensure_time(value)?;
    reminder.times[index] = value.to_string();
    Ok(())
}

/// 翻转启用开关，需求 R03-04。
pub fn toggle_enabled(reminder: &mut Reminder) {
    reminder.enabled = !reminder.enabled;
}

/// 标题的字数（按 Unicode 字符计，不按字节）。
pub fn title_len(text: &str) -> usize {
    text.chars().count()
}

/// 按 48 字截断标题，需求 R03-14。
pub fn truncate_title(text: &str) -> String {
    text.chars().take(MAX_TITLE_CHARS).collect()
}

/// 写入标题并按 48 字截断，需求 R03-14。
pub fn set_title(reminder: &mut Reminder, raw: &str) {
    reminder.title = truncate_title(raw);
}

/// 在预提醒正文（锁屏设置里的全局文案）的光标处插入 `{remaining}`，需求 R03-15。
///
/// 光标位置按字符计；越界时贴到末尾，中文与 emoji 都不会切坏字节。
///
/// # 返回值
/// 插入后的新光标位置（字符数）。
pub fn insert_remaining(text: &mut String, caret_chars: usize) -> usize {
    let total = text.chars().count();
    let caret = caret_chars.min(total);
    let byte = text
        .char_indices()
        .nth(caret)
        .map_or(text.len(), |(index, _)| index);
    text.insert_str(byte, REMAINING_VAR);
    caret + REMAINING_VAR.chars().count()
}

/// 从列表删除一条提醒，需求 R03-18。
///
/// 删除前的确认框由界面负责；这里只守住「至少保留一条」。
///
/// # Errors
/// 找不到返回 `reminder-not-found`；只剩一条返回 `reminder-last`。
pub fn remove(list: &mut Vec<Reminder>, id: &str) -> DomainResult<()> {
    let index = list
        .iter()
        .position(|reminder| reminder.id == id)
        .ok_or_else(|| DomainError::new("reminder-not-found", "提醒不存在"))?;
    if list.len() <= 1 {
        return Err(DomainError::new(
            "reminder-last",
            "至少保留一条提醒，可以先关闭它",
        ));
    }
    list.remove(index);
    Ok(())
}

/// 把一条（可能来自旧数据或导入文本的）提醒整形到合法范围。
///
/// 数值夹取、标题截断、非法时间点丢弃、空内容回落随机轮换；
/// 固定提醒清空生效时段，小时单位除不尽时回落到分钟。
pub fn normalize(reminder: &mut Reminder) {
    reminder.gap = reminder.gap.clamp(MIN_GAP_MINUTES, MAX_GAP_MINUTES);
    reminder.lock_duration = reminder.lock_duration.min(MAX_DURATION_MINUTES);
    if reminder.popup_hold > MAX_POPUP_HOLD_SEC {
        reminder.popup_hold = MAX_POPUP_HOLD_SEC;
    }
    reminder.title = truncate_title(&reminder.title);
    reminder.times.retain(|time| is_hhmm(time));
    match reminder.mode {
        ReminderMode::Interval => {
            if !is_hhmm(&reminder.from) {
                reminder.from = DEFAULT_INTERVAL_FROM.to_string();
            }
            if !is_hhmm(&reminder.to) {
                reminder.to = DEFAULT_INTERVAL_TO.to_string();
            }
        }
        ReminderMode::Fixed => {
            reminder.from.clear();
            reminder.to.clear();
        }
    }
    if reminder.content_bg.is_empty() {
        reminder.content_bg = RANDOM_CONTENT.to_string();
    }
    if reminder.gap_unit == Some(DurationUnit::Hour) && !reminder.gap.is_multiple_of(60) {
        reminder.gap_unit = Some(DurationUnit::Min);
    }
}

/// 校验一条提醒是否满足全部取值与格式约束。
///
/// # Errors
/// 返回第一个不合法的字段，业务码见各分支。
pub fn validate(reminder: &Reminder) -> DomainResult<()> {
    if !(MIN_GAP_MINUTES..=MAX_GAP_MINUTES).contains(&reminder.gap) {
        return Err(DomainError::new(
            "gap-out-of-range",
            "提醒间隔需在 5 到 180 分钟之间",
        ));
    }
    if reminder.lock_duration > MAX_DURATION_MINUTES {
        return Err(DomainError::new(
            "lock-duration-out-of-range",
            "锁屏时长需在 0 到 180 分钟之间（0 表示跟随默认）",
        ));
    }
    if reminder.popup_hold > MAX_POPUP_HOLD_SEC {
        return Err(DomainError::new(
            "popup-hold-out-of-range",
            "弹出时长需在 0 到 3600 秒之间（0 表示不自动收起）",
        ));
    }
    if title_len(&reminder.title) > MAX_TITLE_CHARS {
        return Err(DomainError::new("title-too-long", "提醒标题最多 48 字"));
    }
    if reminder.mode == ReminderMode::Interval
        && (!is_hhmm(&reminder.from) || !is_hhmm(&reminder.to))
    {
        return Err(DomainError::new("invalid-time", "生效时段需为 HH:MM 格式"));
    }
    if reminder.times.iter().any(|time| !is_hhmm(time)) {
        return Err(DomainError::new("invalid-time", "时间点需为 HH:MM 格式"));
    }
    if reminder.gap_unit == Some(DurationUnit::Hour) && !reminder.gap.is_multiple_of(60) {
        return Err(DomainError::new("unit-mismatch", "间隔选小时时需为整小时"));
    }
    Ok(())
}
