//! 命令层：每个子模块对应一类用户意图。
//!
//! 命令函数只做参数接收与结果返回，业务规则放在 [`crate::domain`]，
//! 开窗与广播通过 [`crate::app::engine`]。

pub mod board_cmd;
pub mod data_cmd;
pub mod library_cmd;
pub mod noise_cmd;
pub mod pages_cmd;
pub mod player_cmd;
pub mod reminder_cmd;
pub mod scheduler_cmd;
pub mod session_cmd;
pub mod settings_cmd;
pub mod shell_cmd;
pub mod task_shared;
pub mod toast_cmd;
pub mod today_cmd;
pub mod tpl_cmd;
pub mod tray_cmd;
pub mod ui;
pub mod window_cmd;
