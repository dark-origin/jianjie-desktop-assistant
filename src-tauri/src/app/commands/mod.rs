//! 命令层：每个子模块对应一类用户意图。
//!
//! 命令函数只做参数接收与结果返回，业务规则放在 [`crate::domain`]，
//! 落盘通过 [`crate::repo`]。

pub mod library;
pub mod reminder;
pub mod scheduler;
pub mod settings;
pub mod task;
