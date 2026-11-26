//! 托盘与调试命令：托盘状态、退出、以及真机用例用的动作入口。
//!
//! `debug_*` 与真实的托盘点击、快捷键、系统唤醒走同一个处理函数，因此真机用例
//! 验证的是真实链路，只是省掉了模拟鼠标与睡眠的步骤。

use std::sync::Mutex;

use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::app::{engine, state, tray};
use crate::domain::model::TrayState;

/// 读取托盘对外状态。
#[tauri::command]
pub fn tray_get_state(app: AppHandle, state: State<'_, Mutex<AppState>>) -> TrayState {
    let guard = state::lock(&state);
    let config = engine::config_of(&guard);
    let view = guard.scheduler.view(&config, engine::now_ms());
    let present = app.tray_by_id(tray::TRAY_ID).is_some();
    TrayState {
        dot_state: crate::domain::text::dot_state(
            guard.session.is_locked(),
            view.paused,
            guard.session.is_card_open(),
        ),
        pause_text: view.menu_pause_text,
        tray_style: config.tray_style,
        present,
    }
}

/// 直接退出，不弹确认框（真机用例收尾用）。
#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}

/// 触发一个托盘菜单项。
#[tauri::command]
pub fn debug_tray_item(app: AppHandle, item: String) {
    engine::handle_tray_item(&app, &item);
}

/// 触发一次快捷键动作。
#[tauri::command]
pub fn debug_hotkey(app: AppHandle, key: String) {
    engine::handle_hotkey(&app, &key);
}

/// 模拟系统唤醒。
#[tauri::command]
pub fn debug_resume(app: AppHandle) {
    engine::on_resume(&app);
}
