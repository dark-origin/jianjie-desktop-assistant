//! Tauri 壳层装配。
//!
//! 这里只做接线：注册命令与插件，把托盘、热键、事件、媒体的初始化位置留给
//! 对应子模块。业务规则一律留在 [`crate::domain`]。

pub mod commands;
pub mod events;
pub mod hotkeys;
pub mod media;
pub mod tray;

use tauri::Builder;

/// 构建应用实例：注册插件与全部命令。
///
/// 后续接入顺序：托盘图标 → 全局热键 → 调度器启动 → 事件推送。
pub fn build() -> Builder<tauri::Wry> {
    Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::settings::ping_settings,
            commands::reminder::ping_reminder,
            commands::library::ping_library,
            commands::task::ping_task,
            commands::scheduler::ping_scheduler,
        ])
}
