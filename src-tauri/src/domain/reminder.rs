//! 提醒：一条提醒的类型、调度方式与弹出内容定义。

use serde::{Deserialize, Serialize};

use crate::domain::model::Id;

/// 提醒类型，决定到点后进入健康锁屏还是只弹一条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderKind {
    /// 锁屏提醒。
    LockScreen,
    /// 弹窗提醒。
    Popup,
}

/// 生效时段，格式为「时:分」。开始晚于结束时表示跨夜。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeWindow {
    /// 开始时刻，例如 `22:00`。
    pub start: String,
    /// 结束时刻，例如 `06:00`。
    pub end: String,
}

/// 调度方式：间隔提醒与定时提醒二选一。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Schedule {
    /// 在生效时段内每隔若干分钟触发一次。
    Interval {
        /// 提醒间隔，单位分钟（5–180）。
        minutes: u32,
        /// 生效时段。
        window: TimeWindow,
    },
    /// 每天在固定的多个时刻各触发一次。
    FixedTimes {
        /// 时刻列表，格式为「时:分」。
        times: Vec<String>,
    },
}

/// 一条提醒的完整定义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    /// 提醒标识。
    pub id: Id,
    /// 列表里显示的名称。
    pub title: String,
    /// 提醒类型，新建后不可更改。
    pub kind: ReminderKind,
    /// 是否启用；关掉的提醒不会触发。
    pub enabled: bool,
    /// 调度方式。
    pub schedule: Schedule,
}
