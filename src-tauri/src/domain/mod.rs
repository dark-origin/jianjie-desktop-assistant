//! 纯业务逻辑层。
//!
//! 本目录禁止依赖 Tauri：类型只描述业务状态与规则，可以脱离桌面外壳单独测试。
//! 时间一律由调用方传入（`clock` 模块只提供换算），规则函数返回事件列表，
//! 副作用由应用层执行。

pub mod clock;
pub mod error;
pub mod library;
pub mod markdown;
pub mod model;
pub mod noise;
pub mod pick;
pub mod reminder;
pub mod scheduler;
pub mod seed;
pub mod session;
pub mod settings;
pub mod task_tree;
pub mod text;
