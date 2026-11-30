//! 提醒管理规则：默认值、间隔与提前时间的单位换算、时段、类型不可改、
//! 时间点、标题长度、剩余时间占位符与删除保护。
//!
//! 对应需求 03 的 5.2 规则清单（R03-03 至 R03-20）。规则函数只改写调用方传入的
//! `Reminder` 或列表，不读时钟、不碰文件；广播与选中项由命令层负责。

use crate::domain::error::DomainError;
use crate::domain::model::{DurationUnit, Id, Reminder, ReminderKind, ReminderMode};
use crate::domain::pick::{NO_VIDEO, RANDOM_CONTENT};
use crate::domain::settings::{DomainResult, is_hhmm};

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
/// 弹窗时长可选项（秒）；0 表示不自动收起，需求 R03-12。
pub const POPUP_HOLD_OPTIONS: [u32; 4] = [10, 20, 30, 0];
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
    /// 预提醒正文。
    PreBody(String),
    /// 正式正文。
    Body(String),
    /// 间隔输入值，单位取当前 `gap_unit`。
    Gap(u32),
    /// 间隔显示单位。
    GapUnit(DurationUnit),
    /// 提前时间输入值，单位取当前 `advance_unit`。
    Advance(u32),
    /// 提前时间显示单位。
    AdvanceUnit(DurationUnit),
    /// 生效时段开始。
    From(String),
    /// 生效时段结束。
    To(String),
    /// 弹窗时长（秒）。
    PopupHold(u32),
    /// 弹出内容 · 视频。
    ContentVideo(String),
    /// 弹出内容 · 背景图。
    ContentBg(String),
    /// 提醒类型；需求 R03-03 规定新增后不可改，写入时返回错误。
    Kind(ReminderKind),
}

/// 可切换显示单位的两个时长字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationField {
    /// 间隔。
    Gap,
    /// 提前时间。
    Advance,
}

/// 新建一条提醒，填入需求 03 规定的默认值。
///
/// 锁屏提醒默认每 60 分钟、提前 60 秒；弹窗提醒默认每 45 分钟、不提前。
pub fn create(id: Id, kind: ReminderKind) -> Reminder {
    let (name, gap, advance, title, pre_body, body, times) = match kind {
        ReminderKind::Lock => (
            "新锁屏提醒",
            60,
            60,
            "该休息了",
            "还有 {remaining}就要休息了，先把手上的事收个尾。",
            "离开屏幕，活动一下肩颈和眼睛。",
            vec![DEFAULT_TIME_POINT.to_string()],
        ),
        ReminderKind::Popup => (
            "新提醒",
            45,
            0,
            "休息一下",
            "",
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
        advance,
        advance_unit: Some(DurationUnit::Min),
        title: title.to_string(),
        pre_body: pre_body.to_string(),
        body: body.to_string(),
        show_video: true,
        content_video: RANDOM_CONTENT.to_string(),
        content_bg: RANDOM_CONTENT.to_string(),
        popup_hold: DEFAULT_POPUP_HOLD,
        noise_enabled: false,
        noise_id: "default".to_string(),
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
        ReminderField::PreBody(value) => reminder.pre_body = value,
        ReminderField::Body(value) => reminder.body = value,
        ReminderField::Gap(raw) => set_gap_input(reminder, raw),
        ReminderField::GapUnit(unit) => set_unit(reminder, DurationField::Gap, unit),
        ReminderField::Advance(raw) => set_advance_input(reminder, raw),
        ReminderField::AdvanceUnit(unit) => set_unit(reminder, DurationField::Advance, unit),
        ReminderField::From(text) => {
            ensure_time(&text)?;
            reminder.from = text;
        }
        ReminderField::To(text) => {
            ensure_time(&text)?;
            reminder.to = text;
        }
        ReminderField::PopupHold(seconds) => {
            if !POPUP_HOLD_OPTIONS.contains(&seconds) {
                return Err(DomainError::new(
                    "invalid-popup-hold",
                    "弹出时长只能选 10 秒、20 秒、30 秒或不自动收起",
                ));
            }
            reminder.popup_hold = seconds;
        }
        ReminderField::ContentVideo(value) => set_content_video(reminder, &value),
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

/// 把输入值按当前提前时间单位换算成秒。
fn advance_seconds(unit: DurationUnit, raw: u32) -> i64 {
    match unit {
        DurationUnit::Sec => i64::from(raw),
        DurationUnit::Min => i64::from(raw) * 60,
        DurationUnit::Hour => i64::from(raw) * 3600,
    }
}

/// 写入间隔输入值：换算成分钟后夹到 5–180，需求 R03-06。
pub fn set_gap_input(reminder: &mut Reminder, raw: u32) {
    let unit = reminder.gap_unit.unwrap_or(DurationUnit::Min);
    reminder.gap =
        gap_minutes(unit, raw).clamp(i64::from(MIN_GAP_MINUTES), i64::from(MAX_GAP_MINUTES)) as u32;
}

/// 写入提前时间输入值：换算成秒后夹到 0–3600，需求 R03-10。
///
/// 该字段只对锁屏提醒有意义；弹窗提醒即使带了值，界面也不展示。
pub fn set_advance_input(reminder: &mut Reminder, raw: u32) {
    let unit = reminder.advance_unit.unwrap_or(DurationUnit::Min);
    reminder.advance = advance_seconds(unit, raw).clamp(0, i64::from(MAX_ADVANCE_SEC)) as u32;
}

/// 切换显示单位；选小时但当前值除不尽时回落到分钟，避免「每 0.75 小时」。
///
/// 间隔以 60 分钟为整小时，提前时间以 3600 秒为整小时。
pub fn set_unit(reminder: &mut Reminder, field: DurationField, unit: DurationUnit) {
    let (base, step) = match field {
        DurationField::Gap => (reminder.gap, 60),
        DurationField::Advance => (reminder.advance, 3600),
    };
    let next = if unit == DurationUnit::Hour && base % step != 0 {
        DurationUnit::Min
    } else {
        unit
    };
    match field {
        DurationField::Gap => reminder.gap_unit = Some(next),
        DurationField::Advance => reminder.advance_unit = Some(next),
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

/// 在预提醒正文的光标处插入 `{remaining}`，需求 R03-15。
///
/// 光标位置按字符计；越界时贴到末尾，中文与 emoji 都不会切坏字节。
///
/// # 返回值
/// 插入后的新光标位置（字符数）。
pub fn insert_remaining(reminder: &mut Reminder, caret_chars: usize) -> usize {
    let total = reminder.pre_body.chars().count();
    let caret = caret_chars.min(total);
    let byte = reminder
        .pre_body
        .char_indices()
        .nth(caret)
        .map_or(reminder.pre_body.len(), |(index, _)| index);
    reminder.pre_body.insert_str(byte, REMAINING_VAR);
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

/// 写入「弹出内容 · 视频」：`none` 表示只显示背景图，空串表示随机轮换。
fn set_content_video(reminder: &mut Reminder, value: &str) {
    if value == NO_VIDEO {
        reminder.show_video = false;
        reminder.content_video = NO_VIDEO.to_string();
        return;
    }
    reminder.show_video = true;
    reminder.content_video = if value.is_empty() {
        RANDOM_CONTENT.to_string()
    } else {
        value.to_string()
    };
}

/// 把一条（可能来自旧数据或导入文本的）提醒整形到合法范围。
///
/// 数值夹取、标题截断、非法时间点丢弃、空内容回落随机轮换；
/// 固定提醒清空生效时段，小时单位除不尽时回落到分钟。
pub fn normalize(reminder: &mut Reminder) {
    reminder.gap = reminder.gap.clamp(MIN_GAP_MINUTES, MAX_GAP_MINUTES);
    reminder.advance = reminder.advance.min(MAX_ADVANCE_SEC);
    if !POPUP_HOLD_OPTIONS.contains(&reminder.popup_hold) {
        reminder.popup_hold = DEFAULT_POPUP_HOLD;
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
    if reminder.content_video.is_empty() {
        reminder.show_video = true;
        reminder.content_video = RANDOM_CONTENT.to_string();
    }
    if reminder.content_bg.is_empty() {
        reminder.content_bg = RANDOM_CONTENT.to_string();
    }
    if reminder.gap_unit == Some(DurationUnit::Hour) && !reminder.gap.is_multiple_of(60) {
        reminder.gap_unit = Some(DurationUnit::Min);
    }
    if reminder.advance_unit == Some(DurationUnit::Hour) && !reminder.advance.is_multiple_of(3600) {
        reminder.advance_unit = Some(DurationUnit::Min);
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
    if reminder.advance > MAX_ADVANCE_SEC {
        return Err(DomainError::new(
            "advance-out-of-range",
            "提前时间需在 0 到 3600 秒之间",
        ));
    }
    if !POPUP_HOLD_OPTIONS.contains(&reminder.popup_hold) {
        return Err(DomainError::new(
            "invalid-popup-hold",
            "弹出时长只能选 10 秒、20 秒、30 秒或不自动收起",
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
    if reminder.advance_unit == Some(DurationUnit::Hour) && !reminder.advance.is_multiple_of(3600) {
        return Err(DomainError::new(
            "unit-mismatch",
            "提前时间选小时时需为整小时",
        ));
    }
    Ok(())
}
