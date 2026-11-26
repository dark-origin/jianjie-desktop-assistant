//! 命令层：每个子模块对应一类用户意图。
//!
//! 命令函数只做参数接收与结果返回，业务规则放在 [`crate::domain`]，
//! 开窗与广播通过 [`crate::app::engine`]。

pub mod data_cmd;
pub mod library;
pub mod noise_cmd;
pub mod reminder;
pub mod scheduler;
pub mod scheduler_cmd;
pub mod session_cmd;
pub mod settings;
pub mod task;
pub mod toast_cmd;
pub mod tray_cmd;
pub mod window_cmd;
