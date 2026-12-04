//! Tauri 壳层装配。
//!
//! 这里只做接线：注册插件与全部命令、托管运行时状态、建立托盘与全局热键、启动心跳。
//! 业务规则一律留在 [`crate::domain`]，副作用统一由 [`engine`] 执行。

pub mod autostart;
pub mod commands;
pub mod engine;
pub mod events;
pub mod hotkeys;
pub mod library_scan;
pub mod media;
pub mod media_meta;
pub mod noise_store;
pub mod single_instance;
pub mod state;
pub mod store;
pub mod tray;
pub mod windows;

use std::sync::Mutex;

use tauri::{Builder, Manager};

use crate::app::state::AppState;

/// 构建应用实例：插件、状态、命令、托盘、热键与心跳。
///
/// 启动时先过单实例守卫：已有实例在运行就打印提示并以退出码 1 结束进程。
pub fn build() -> Builder<tauri::Wry> {
    ensure_single_instance();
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
            commands::noise_cmd::noise_get,
            commands::noise_cmd::noise_import,
            commands::noise_cmd::noise_delete,
            commands::noise_cmd::noise_default,
            commands::noise_cmd::noise_rescan,
            commands::noise_cmd::noise_open_dir,
            commands::data_cmd::data_pull,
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
            commands::window_cmd::window_always_on_top,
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
            // settings 组（24）
            commands::settings_cmd::settings_get,
            commands::settings_cmd::settings_flag,
            commands::settings_cmd::settings_value,
            commands::settings_cmd::settings_value_live,
            commands::settings_cmd::settings_value_press,
            commands::settings_cmd::settings_value_flag,
            commands::settings_cmd::settings_hotkey,
            commands::settings_cmd::settings_hotkey_set,
            commands::settings_cmd::settings_hotkey_cancel,
            commands::settings_cmd::settings_check_update,
            commands::settings_cmd::settings_cue_play,
            commands::settings_cmd::settings_pause_toggle,
            commands::settings_cmd::settings_snooze_add,
            commands::settings_cmd::settings_snooze_del,
            commands::settings_cmd::settings_snooze_set,
            commands::settings_cmd::settings_snooze_reset,
            commands::settings_cmd::settings_lib_path,
            commands::settings_cmd::settings_cfg_export,
            commands::settings_cmd::settings_cfg_import,
            commands::settings_cmd::settings_cfg_reset,
            commands::settings_cmd::settings_save,
            commands::settings_cmd::settings_apply,
            commands::settings_cmd::settings_cancel,
            commands::settings_cmd::settings_export_copy,
            // reminders 组（13）
            commands::reminder_cmd::reminders_get,
            commands::reminder_cmd::rem_select,
            commands::reminder_cmd::rem_on,
            commands::reminder_cmd::rem_add,
            commands::reminder_cmd::rem_del,
            commands::reminder_cmd::rem_seg,
            commands::reminder_cmd::rem_time_add,
            commands::reminder_cmd::rem_time_del,
            commands::reminder_cmd::rem_time,
            commands::reminder_cmd::rem_field,
            commands::reminder_cmd::rem_var,
            commands::reminder_cmd::rem_preview,
            commands::reminder_cmd::rem_lock_preview,
            // library 组（9）
            commands::library_cmd::library_get,
            commands::library_cmd::lib_search,
            commands::library_cmd::lib_import,
            commands::library_cmd::lib_rename,
            commands::library_cmd::lib_select,
            commands::library_cmd::lib_preview,
            commands::library_cmd::lib_bind,
            commands::library_cmd::lib_delete,
            commands::library_cmd::lib_field,
            commands::library_cmd::lib_open_dir,
            commands::library_cmd::lib_rescan,
            // templates 组（19）
            commands::tpl_cmd::templates_get,
            commands::tpl_cmd::tpl_select,
            commands::tpl_cmd::tpl_add,
            commands::tpl_cmd::tpl_capture,
            commands::tpl_cmd::tpl_del,
            commands::tpl_cmd::tpl_name,
            commands::tpl_cmd::tpl_md,
            commands::tpl_cmd::tpl_item_new,
            commands::tpl_cmd::tpl_item_save,
            commands::tpl_cmd::tpl_item_delete,
            commands::tpl_cmd::tpl_item_toggle,
            commands::tpl_cmd::tpl_item_level,
            commands::tpl_cmd::tpl_item_reorder,
            commands::tpl_cmd::tpl_item_child,
            commands::tpl_cmd::tpl_append_open,
            commands::tpl_cmd::tpl_append_tpl,
            commands::tpl_cmd::tpl_append_toggle,
            commands::tpl_cmd::tpl_append_all,
            commands::tpl_cmd::tpl_append_none,
            commands::tpl_cmd::tpl_append_ok,
            // board 组（30）
            commands::board_cmd::board_get,
            commands::board_cmd::lane_del,
            commands::board_cmd::lane_fold,
            commands::board_cmd::lane_mode,
            commands::board_cmd::lane_resize,
            commands::board_cmd::board_hide_done,
            commands::board_cmd::board_fold_title,
            commands::board_cmd::lane_move,
            commands::board_cmd::lane_task_add,
            commands::board_cmd::todo_toggle,
            commands::board_cmd::todo_edit,
            commands::board_cmd::todo_delete,
            commands::board_cmd::todo_level,
            commands::board_cmd::todo_child,
            commands::board_cmd::todo_move,
            commands::board_cmd::todo_reorder,
            commands::board_cmd::task_save,
            commands::board_cmd::task_title_check,
            commands::board_cmd::task_delete,
            commands::board_cmd::group_open,
            commands::board_cmd::group_add,
            commands::board_cmd::group_up,
            commands::board_cmd::group_down,
            commands::board_cmd::group_color,
            commands::board_cmd::group_name,
            commands::board_cmd::group_del,
            commands::board_cmd::group_save,
            commands::board_cmd::board_import,
            commands::board_cmd::md_mode,
            commands::board_cmd::md_import_run,
            commands::board_cmd::board_export,
            commands::board_cmd::category_open,
            commands::board_cmd::category_add,
            commands::board_cmd::category_up,
            commands::board_cmd::category_down,
            commands::board_cmd::category_color,
            commands::board_cmd::category_name,
            commands::board_cmd::category_del,
            commands::board_cmd::category_save,
            commands::board_cmd::lane_categorize,
            commands::board_cmd::category_fold,
            commands::board_cmd::category_move,
            commands::board_cmd::lane_edit,
            // today 组（11）
            commands::today_cmd::today_get,
            commands::today_cmd::today_add,
            commands::today_cmd::today_md,
            commands::today_cmd::today_clear,
            commands::today_cmd::today_toggle,
            commands::today_cmd::today_edit,
            commands::today_cmd::today_delete,
            commands::today_cmd::today_level,
            commands::today_cmd::today_reorder,
            commands::today_cmd::today_task_save,
            commands::today_cmd::today_child,
            commands::today_cmd::today_task_delete,
            // player 组（17）
            commands::player_cmd::player_get,
            commands::player_cmd::p_tasks_toggle,
            commands::player_cmd::p_task_toggle,
            commands::player_cmd::p_task_add,
            commands::player_cmd::p_task_del,
            commands::player_cmd::carousel_go,
            commands::player_cmd::p_toggle,
            commands::player_cmd::video_list,
            commands::player_cmd::video_picker_close,
            commands::player_cmd::video_picker_random,
            commands::player_cmd::video_picker_pick,
            commands::player_cmd::player_toggle,
            commands::player_cmd::player_mute,
            commands::player_cmd::player_volume,
            commands::player_cmd::player_seek,
            commands::player_cmd::p_seek,
            commands::player_cmd::player_sound,
            commands::player_cmd::player_noise_pick,
            // pages 组（7）
            commands::pages_cmd::pages_get,
            commands::pages_cmd::toast_get,
            commands::pages_cmd::video_open,
            commands::pages_cmd::vm_close,
            commands::pages_cmd::vm_toggle,
            commands::pages_cmd::vm_mute,
            commands::pages_cmd::vm_max,
            // shell 组（5）
            commands::shell_cmd::shell_get,
            commands::shell_cmd::open_window,
            commands::shell_cmd::close_window,
            commands::shell_cmd::minimize,
            commands::shell_cmd::settings_tab,
        ])
        .setup(|app| {
            // 先确定运行根目录并建好 config/data/cache，后续落盘统一走 repo::paths。
            crate::repo::paths::init_dirs();
            // 存档恢复（含首启播种）必须先于托盘与热键：窗口 WebView 在 setup 之前
            // 已开始跑 JS，任何命令都可能先到这里拉快照，晚恢复会让前端拿到空数据。
            engine::restore_shared(app.handle());
            // 音频在便携根的 data/Audio 下，静态 conf 表达不了 exe 同级目录，运行期放行。
            use tauri::Manager;
            if let Err(err) = app
                .asset_protocol_scope()
                .allow_directory(crate::repo::paths::noise_audio_dir(), true)
            {
                eprintln!("[app] 放行音频目录失败：{err}");
            }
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
            // 需求 R02-07：「启动后仅在托盘运行」开着时启动不弹主窗口，
            // 窗口等用户点托盘或按热键时再显示；开机自启登记的命令行永远带
            // `--minimized`，这类启动同样只留在托盘。
            if config.tray_only || autostart::launch_minimized() {
                if let Some(window) = handle.get_webview_window(windows::MAIN_LABELS[0]) {
                    let _ = window.hide();
                }
            } else {
                windows::show_main(&handle, "today");
            }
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
            if let tauri::WindowEvent::Focused(false) = event
                && window.label() == windows::TRAY_LABEL
            {
                // 托盘面板失去焦点就收起：与系统菜单的「点别处即关」行为一致。
                windows::hide_window(window.app_handle(), windows::TRAY_LABEL);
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

/// 单实例守卫：已有实例在运行时打印提示并以退出码 1 结束进程。
///
/// 必须在 [`Builder::build`] 之前判定：Tauri 在 `setup` 之前就已按配置建好全部
/// 窗口（见 tauri 源码 `app::setup` 先 `WebviewWindowBuilder::from_config` 再调用
/// 用户钩子），交给 `setup` 检查会让第二个实例先闪一遍窗口再退出。
fn ensure_single_instance() {
    if let Err(err) = single_instance::claim_system() {
        eprintln!("[app] {err}");
        std::process::exit(1);
    }
}
