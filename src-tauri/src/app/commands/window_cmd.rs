//! 窗口命令：主窗口开关、最大化切换与状态查询。

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::app::{engine, windows};
use crate::domain::model::WindowState;

/// 打开一个主窗口。
#[tauri::command]
pub fn window_open(app: AppHandle, target: String) {
    if windows::MAIN_LABELS.contains(&target.as_str()) {
        windows::show_main(&app, &target);
    } else {
        eprintln!("[window] 未知窗口：{target}");
    }
}

/// 隐藏调用它的窗口；主窗口再补一条「已最小化到托盘」提示。
#[tauri::command]
pub fn window_close(window: WebviewWindow, app: AppHandle) {
    let label = window.label().to_string();
    windows::hide_window(&app, &label);
    if windows::MAIN_LABELS.contains(&label.as_str()) {
        engine::push_toast(
            &app,
            crate::domain::model::ToastConfig {
                kind: None,
                title: "已最小化到托盘".into(),
                body: Some("左键点击托盘图标可再次打开设置中心。".into()),
                sticky: None,
                action_label: None,
                action_act: None,
                action_args: None,
            },
        );
    }
}

/// 切换调用窗口的最大化，并广播新状态。
#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow, app: AppHandle) {
    let maximized = windows::toggle_maximize(&window);
    engine::broadcast(&app, crate::app::events::WINDOW_MAXIMIZED, &maximized);
}

/// 查询或设置调用窗口的系统全局置顶状态。
#[tauri::command]
pub fn window_always_on_top(window: WebviewWindow, enabled: Option<bool>) -> Result<bool, String> {
    let result = match enabled {
        Some(value) => window.set_always_on_top(value).map(|()| value),
        None => window.is_always_on_top(),
    };
    result.map_err(|err| {
        eprintln!(
            "[window] 读取或设置全局置顶失败 label={} enabled={enabled:?}：{err}",
            window.label()
        );
        err.to_string()
    })
}

/// 读取某个窗口的几何与状态。
#[tauri::command]
pub fn window_get_state(app: AppHandle, label: String) -> Option<WindowState> {
    if app.get_webview_window(&label).is_none() {
        eprintln!("[window] 找不到窗口：{label}");
    }
    windows::window_state(&app, &label)
}
