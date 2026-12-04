//! 提示条命令：推送、关闭、列表与窗口尺寸上报。

use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use crate::app::state::AppState;
use crate::app::{engine, state};
use crate::domain::model::{ToastConfig, ToastItem};

/// 推一条提示条。
#[tauri::command]
pub fn toast_push(app: AppHandle, cfg: ToastConfig) {
    engine::push_toast(&app, cfg);
    engine::show_toasts_positioned(&app);
}

/// 按 id 关掉一条提示条。
#[tauri::command]
pub fn toast_dismiss(app: AppHandle, id: String, state: State<'_, Mutex<AppState>>) {
    let removed = state::lock(&state).toasts.dismiss(&id);
    engine::broadcast_toasts(&app);
    if removed {
        let manager = app.state::<Mutex<AppState>>();
        let empty = {
            let guard = state::lock(&manager);
            guard.toasts.list().is_empty()
        };
        if empty {
            crate::app::windows::hide_window(&app, crate::app::windows::TOAST_LABEL);
        }
    }
}

/// 读取全部提示条。
#[tauri::command]
pub fn toast_list(state: State<'_, Mutex<AppState>>) -> Vec<ToastItem> {
    state::lock(&state).toasts.list()
}

/// 提示条窗口上报尺寸；只有窗口已经显示时才重新摆放，避免空列表把窗口弹出来。
#[tauri::command]
pub fn toast_fit(app: AppHandle, width: f64, height: f64, state: State<'_, Mutex<AppState>>) {
    {
        let mut guard = state::lock(&state);
        guard.toast_size = Some((width.max(1.0), height.max(1.0)));
    }
    let visible = app
        .get_webview_window(crate::app::windows::TOAST_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    if visible {
        engine::show_toasts_positioned(&app);
    }
}
