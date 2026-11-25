//! 提醒定义相关命令。

/// 提醒通道探针。
#[tauri::command]
pub fn ping_reminder() -> String {
    "pong:reminder".to_string()
}
