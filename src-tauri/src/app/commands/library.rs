//! 内容库相关命令。

/// 内容库通道探针。
#[tauri::command]
pub fn ping_library() -> String {
    "pong:library".to_string()
}
