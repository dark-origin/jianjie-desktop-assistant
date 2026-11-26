//! 后端事件名。
//!
//! 事件名必须与 `src/api/events.ts` 里的 `EVENT_NAMES` 逐字一致，改名时两处一起改。

/// 共享数据快照变更。
pub const DATA_CHANGED: &str = "data://changed";

/// 调度视图变更。
pub const SCHEDULER_CHANGED: &str = "scheduler://changed";

/// 会话视图变更。
pub const SESSION_CHANGED: &str = "session://changed";

/// 提示条队列变更。
pub const TOAST_CHANGED: &str = "toast://changed";

/// 看板或任意窗口的最大化状态变更。
pub const WINDOW_MAXIMIZED: &str = "window://maximized";

/// 设置变更（旧事件，保留给既有前端常量）。
pub const SETTINGS_CHANGED: &str = "settings://changed";

/// 提醒定义变更。
pub const REMINDER_CHANGED: &str = "reminder://changed";

/// 任务树变更。
pub const TASK_TREE_CHANGED: &str = "task-tree://changed";

/// 今日任务清单变更。
pub const TODAY_CHANGED: &str = "today://changed";

/// 模板列表变更。
pub const TEMPLATES_CHANGED: &str = "templates://changed";

/// 内容库变更。
pub const LIBRARY_CHANGED: &str = "library://changed";

/// 白噪音库变更。
pub const NOISE_CHANGED: &str = "noise://changed";
