//! 调度器：暂停状态的来源与调度器对外展示的状态。

use serde::{Deserialize, Serialize};

use crate::domain::model::Timestamp;

/// 暂停原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PauseReason {
    /// 用户手动暂停。
    Manual,
    /// 处在自动暂停时段内。
    ScheduledWindow,
    /// 正在全屏播放锁屏视频。
    FullscreenPlayback,
}

/// 调度器对外展示的状态快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerState {
    /// 当前暂停原因；`None` 表示正常运行。
    pub pause_reason: Option<PauseReason>,
    /// 手动暂停的截止时刻；`None` 表示未设置或已恢复。
    pub paused_until: Option<Timestamp>,
    /// 下一条提醒的触发时刻；`None` 表示当前没有排期。
    pub next_fire_at: Option<Timestamp>,
}
