//! 纯业务逻辑层。
//!
//! 本目录禁止依赖 Tauri：类型只描述业务状态与规则，可以脱离桌面外壳单独测试。

pub mod library;
pub mod markdown;
pub mod model;
pub mod reminder;
pub mod scheduler;
pub mod settings;
pub mod task_tree;
