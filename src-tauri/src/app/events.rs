//! 后端事件：状态变更后向前端推送快照。
//!
//! 事件名必须与 `src/api/events.ts` 里的 `EVENT_NAMES` 逐字一致，改名时两处一起改。
//! 待实现：各业务模块在写入成功后调用 `AppHandle::emit`，前端据此刷新镜像。

/// 设置变更。
pub const SETTINGS_CHANGED: &str = "settings://changed";

/// 提醒定义变更。
pub const REMINDER_CHANGED: &str = "reminder://changed";

/// 调度器心跳。
pub const SCHEDULER_TICK: &str = "scheduler://tick";

/// 任务树变更，计划看板与今日清单共用。
pub const TASK_TREE_CHANGED: &str = "task-tree://changed";

/// 内容库变更。
pub const LIBRARY_CHANGED: &str = "library://changed";
