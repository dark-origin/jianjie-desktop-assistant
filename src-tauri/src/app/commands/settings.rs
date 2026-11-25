//! 设置相关命令。

/// 设置通道探针：前端启动时用它确认命令已注册。
#[tauri::command]
pub fn ping_settings() -> String {
    "pong:settings".to_string()
}
