//! 文案拼装：暂停状态、退出提示、节奏说明与时长格式。
//!
//! 全部是纯函数：只做字符串拼装与数值格式化，不读时钟、不读全局状态，
//! 调用方把当前时间、配置与提醒原样传进来。文案与前端逐字一致，
//! 因为测试与截图会直接比对这里的输出。

use crate::domain::model::{
    AppConfig, DurationUnit, ExitMethod, PauseSource, PopupPosition, Reminder, ReminderMode,
    TrayDotState,
};

/// 时长单位对应的中文量词。
fn unit_text(unit: DurationUnit) -> &'static str {
    match unit {
        DurationUnit::Sec => "秒",
        DurationUnit::Min => "分钟",
        DurationUnit::Hour => "小时",
    }
}

/// 去掉小数末尾多余的 0，例如 `2.00` 输出 `2`、`2.50` 输出 `2.5`。
fn trim_zeroes(text: String) -> String {
    if !text.contains('.') {
        return text;
    }
    let trimmed = text.trim_end_matches('0');
    trimmed.trim_end_matches('.').to_string()
}

/// 按单位换算间隔分钟数，保留两位小数后去掉多余的 0。
///
/// `gap` 以分钟存储：秒单位乘 60、小时单位除以 60。
fn gap_amount(gap: u32, unit: DurationUnit) -> String {
    let value = match unit {
        DurationUnit::Hour => f64::from(gap) / 60.0,
        DurationUnit::Sec => f64::from(gap) * 60.0,
        DurationUnit::Min => f64::from(gap),
    };
    trim_zeroes(format!("{:.2}", value))
}

/// 把秒数格式化成 `mm:ss`，四舍五入。
pub fn fmt_clock(total_seconds: f64) -> String {
    let seconds = total_seconds.max(0.0).round() as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// 把秒数格式化成「N 秒」「N 分钟」「N 分 M 秒」。
pub fn fmt_span(total_seconds: f64) -> String {
    let seconds = total_seconds.max(0.0).round() as u64;
    let minutes = seconds / 60;
    let rest = seconds % 60;
    if minutes == 0 {
        return format!("{rest} 秒");
    }
    if rest == 0 {
        return format!("{minutes} 分钟");
    }
    format!("{minutes} 分 {rest} 秒")
}

/// 设置页与托盘菜单共用的五种状态文字。
///
/// `reason` 为当前暂停来源；`in_window` 表示此刻是否落在暂停时段；
/// `suppressed` 表示本时段内已手动恢复过；`pause_to` 是时段结束文字。
pub fn pause_status_text(
    reason: Option<PauseSource>,
    in_window: bool,
    suppressed: bool,
    pause_to: &str,
) -> String {
    match reason {
        None if in_window && !suppressed => "时段内自动暂停".to_string(),
        None => "运行中".to_string(),
        Some(PauseSource::Stage) => "全屏播放中".to_string(),
        Some(PauseSource::Window) => {
            let until = if pause_to.is_empty() {
                "时段结束"
            } else {
                pause_to
            };
            format!("暂停到 {until}")
        }
        Some(PauseSource::Manual) => "已暂停".to_string(),
    }
}

/// 健康锁屏底部的退出提示。
pub fn exit_hint(config: &AppConfig) -> String {
    match config.exit_method {
        ExitMethod::Button => "点击右上角「退出」返回工作现场".to_string(),
        ExitMethod::Esc => "按 ESC 退出".to_string(),
        ExitMethod::Click => "单击空白处退出".to_string(),
        ExitMethod::DoubleClick => "双击空白处退出".to_string(),
        ExitMethod::Hotkey => format!("按 {} 退出", config.lock_hotkey.join(" + ")),
    }
}

/// 提醒列表第二行的节奏文案。
pub fn schedule_text(reminder: &Reminder) -> String {
    match reminder.mode {
        ReminderMode::Fixed => {
            let times = if reminder.times.is_empty() {
                "未设置".to_string()
            } else {
                reminder.times.join(" / ")
            };
            format!("定时提醒 · {times}")
        }
        ReminderMode::Interval => {
            let unit = reminder.gap_unit.unwrap_or(DurationUnit::Min);
            let span = if !reminder.from.is_empty() && !reminder.to.is_empty() {
                format!("（{}–{}）", reminder.from, reminder.to)
            } else {
                String::new()
            };
            format!(
                "间隔提醒 · 每 {} {}{span}",
                gap_amount(reminder.gap, unit),
                unit_text(unit)
            )
        }
    }
}

/// 弹窗落点的中文名。
pub fn position_label(position: PopupPosition) -> &'static str {
    match position {
        PopupPosition::BottomRight => "桌面右下角",
        PopupPosition::BottomLeft => "桌面左下角",
        PopupPosition::TopRight => "桌面右上角",
        PopupPosition::TopLeft => "桌面左上角",
        PopupPosition::Center => "屏幕中央",
    }
}

/// 托盘圆点四态，优先级：护眼播放 > 暂停 > 提醒中 > 常态。
pub fn dot_state(lock_open: bool, paused: bool, card_open: bool) -> TrayDotState {
    if lock_open {
        return TrayDotState::Eyecare;
    }
    if paused {
        return TrayDotState::Paused;
    }
    if card_open {
        return TrayDotState::Reminding;
    }
    TrayDotState::Normal
}
