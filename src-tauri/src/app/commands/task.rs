//! 任务与分组相关命令，计划看板和今日清单共用。

/// 任务通道探针。
#[tauri::command]
pub fn ping_task() -> String {
    "pong:task".to_string()
}
