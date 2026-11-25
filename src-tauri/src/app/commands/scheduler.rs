//! 调度相关命令：暂停、恢复、查询下一次触发时间。

/// 调度器通道探针。
#[tauri::command]
pub fn ping_scheduler() -> String {
    "pong:scheduler".to_string()
}
