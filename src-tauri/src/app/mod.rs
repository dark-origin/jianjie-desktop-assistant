//! Tauri 壳层装配。
//!
//! 这里只做接线：注册插件与全部命令、托管运行时状态、建立托盘与全局热键、启动心跳。
//! 业务规则一律留在 [`crate::domain`]，副作用统一由 [`engine`] 执行。

pub mod commands;
pub mod engine;
pub mod events;
pub mod hotkeys;
pub mod media;
pub mod noise_store;
pub mod state;
pub mod store;
pub mod tray;
pub mod windows;

use std::sync::Mutex;

use tauri::{Builder, Manager};

use crate::app::state::AppState;

/// 构建应用实例：插件、状态、命令、托盘、热键与心跳。
pub fn build() -> Builder<tauri::Wry> {
    Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state != tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        return;
                    }
                    if let Some(name) = hotkeys::key_for(app, shortcut) {
                        engine::handle_hotkey(app, name);
                    }
                })
                .build(),
        )
        .manage(Mutex::new(AppState::default()))
        .invoke_handler(tauri::generate_handler![
            commands::settings::ping_settings,
            commands::reminder::ping_reminder,
            commands::library::ping_library,
            commands::noise_cmd::noise_get,
            commands::noise_cmd::noise_import,
            commands::noise_cmd::noise_delete,
            commands::noise_cmd::noise_default,
            commands::task::ping_task,
            commands::scheduler::ping_scheduler,
            commands::data_cmd::data_pull,
            commands::data_cmd::data_init,
            commands::data_cmd::data_commit,
            commands::scheduler_cmd::scheduler_get,
            commands::scheduler_cmd::scheduler_pause,
            commands::scheduler_cmd::scheduler_resume,
            commands::session_cmd::session_get,
            commands::session_cmd::session_open_preview,
            commands::session_cmd::session_dismiss,
            commands::session_cmd::session_snooze,
            commands::session_cmd::session_cancel_lock,
            commands::session_cmd::session_lock_now,
            commands::session_cmd::session_lock_toggle,
            commands::session_cmd::session_lock_seek,
            commands::session_cmd::session_lock_complete,
            commands::session_cmd::session_lock_exit,
            commands::session_cmd::session_stage_fullscreen,
            commands::session_cmd::session_card_fit,
            commands::window_cmd::window_open,
            commands::window_cmd::window_close,
            commands::window_cmd::window_toggle_maximize,
            commands::window_cmd::window_get_state,
            commands::toast_cmd::toast_push,
            commands::toast_cmd::toast_dismiss,
            commands::toast_cmd::toast_list,
            commands::toast_cmd::toast_fit,
            commands::tray_cmd::tray_get_state,
            commands::tray_cmd::app_quit,
            commands::tray_cmd::debug_tray_item,
            commands::tray_cmd::debug_hotkey,
            commands::tray_cmd::debug_resume,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let noise = noise_store::load(&handle);
            {
                let manager = handle.state::<Mutex<AppState>>();
                state::lock(&manager).noise = noise;
            }
            if let Err(err) = tray::build(&handle) {
                eprintln!("[app] 建立托盘失败：{err}");
            }
            let config = {
                let manager = handle.state::<Mutex<AppState>>();
                let guard = state::lock(&manager);
                guard
                    .store
                    .data()
                    .map(|data| data.config_applied.clone())
                    .unwrap_or_default()
            };
            hotkeys::rebind(&handle, &config);
            windows::show_main(&handle, "today");
            engine::start(&handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let label = window.label().to_string();
                let app = window.app_handle().clone();
                if windows::MAIN_LABELS.contains(&label.as_str()) {
                    windows::hide_window(&app, &label);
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
            if let tauri::WindowEvent::Resized(_) = event
                && window.label() == "board"
            {
                let maximized = window.is_maximized().unwrap_or(false);
                let app = window.app_handle().clone();
                engine::broadcast(&app, events::WINDOW_MAXIMIZED, &maximized);
            }
        })
}
