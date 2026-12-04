//! 应用外壳命令：设置页签、主窗口开关与最小化。
//!
//! 真实多窗口下窗口开关由原生命令 `window_open` / `window_close` 负责，这组命令服务
//! 联调台与前端 store：`settings-tab` 决定设置中心当前页签，`open-window` 转到主窗口，
//! `close-window` / `minimize` 隐藏调用窗口。外壳视图只含窗口标识、页签与热键录入项。

use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, WebviewWindow};

use crate::app::windows;

/// 外壳视图变化事件，与前端 `EVENT_NAMES.shellChanged` 逐字一致。
pub const SHELL_CHANGED: &str = "shell://changed";

/// 可打开的三个主窗口。
const WINDOWS: [&str; 3] = ["settings", "board", "today"];

/// 设置中心八个页签，用于校验 `settings-tab` 入参。
const TABS: [&str; 8] = [
    "general",
    "reminders",
    "lock",
    "video",
    "image",
    "noise",
    "today",
    "data",
];

/// 外壳视图，字段与前端 `ShellView` 一致。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellView {
    /// 当前打开的主窗口；真实多窗口下只供联调台使用。
    pub win: Option<String>,
    /// 设置中心当前页签。
    pub settings_tab: String,
    /// 正在录入的热键项，未录入时为 `null`。
    pub hotkey_recording: Option<String>,
}

/// 进程内外壳状态。
#[derive(Debug, Clone)]
struct ShellState {
    /// 联调台显示的窗口。
    win: Option<String>,
    /// 设置中心当前页签。
    settings_tab: String,
    /// 正在录入的热键项。
    hotkey_recording: Option<String>,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            win: None,
            settings_tab: "general".into(),
            hotkey_recording: None,
        }
    }
}

/// 进程内外壳状态。
static SHELL: LazyLock<Mutex<ShellState>> = LazyLock::new(|| Mutex::new(ShellState::default()));

/// 取外壳状态锁；锁中毒时继续用内部数据。
fn shell_state() -> std::sync::MutexGuard<'static, ShellState> {
    SHELL.lock().unwrap_or_else(|poison| {
        eprintln!("[shell] ShellState 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 现取外壳视图。
fn view_of(state: &ShellState) -> ShellView {
    ShellView {
        win: state.win.clone(),
        settings_tab: state.settings_tab.clone(),
        hotkey_recording: state.hotkey_recording.clone(),
    }
}

/// 广播外壳视图。
fn publish(app: &AppHandle, view: &ShellView) {
    crate::app::engine::broadcast(app, SHELL_CHANGED, view);
}

/// 设置检测到的热键录入项；设置模块录入热键时调用，未录入传 `None`。
///
/// 调用方随后应广播外壳视图，让设置窗口同步按钮状态。
pub fn set_hotkey_recording(key: Option<String>) -> ShellView {
    let mut state = shell_state();
    state.hotkey_recording = key;
    view_of(&state)
}

/// 广播当前外壳视图；设置模块改完热键录入项后调用。
pub fn notify(app: &AppHandle) {
    let view = view_of(&shell_state());
    publish(app, &view);
}

/// 读取外壳视图。
#[tauri::command(rename = "shell.get")]
pub fn shell_get() -> ShellView {
    view_of(&shell_state())
}

/// 打开一个主窗口；联调台据此切换舞台窗口。
#[tauri::command(rename = "open-window")]
pub fn open_window(app: AppHandle, win: String) -> ShellView {
    if WINDOWS.contains(&win.as_str()) {
        windows::show_main(&app, &win);
    } else {
        eprintln!("[shell] 未知窗口：{win}");
    }
    let view = {
        let mut state = shell_state();
        state.win = Some(win);
        view_of(&state)
    };
    publish(&app, &view);
    view
}

/// 收起舞台上的窗口并隐藏调用它的窗口。
#[tauri::command(rename = "close-window")]
pub fn close_window(app: AppHandle, window: WebviewWindow) -> ShellView {
    let label = window.label().to_string();
    windows::hide_window(&app, &label);
    finish(&app)
}

/// 最小化调用窗口到托盘。
#[tauri::command]
pub fn minimize(app: AppHandle, window: WebviewWindow) -> ShellView {
    let label = window.label().to_string();
    windows::hide_window(&app, &label);
    finish(&app)
}

/// 切换设置中心页签；非法页签保持原值。
#[tauri::command(rename = "settings-tab")]
pub fn settings_tab(app: AppHandle, tab: String) -> ShellView {
    let view = {
        let mut state = shell_state();
        if TABS.contains(&tab.as_str()) {
            state.settings_tab = tab;
        } else {
            eprintln!("[shell] 未知设置页签：{tab}");
        }
        view_of(&state)
    };
    publish(&app, &view);
    view
}

/// 清空舞台窗口、广播并返回最新外壳视图。
fn finish(app: &AppHandle) -> ShellView {
    let view = {
        let mut state = shell_state();
        state.win = None;
        view_of(&state)
    };
    publish(app, &view);
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 默认页签为「常规」。
    #[test]
    fn default_tab_is_general() {
        let state = ShellState::default();
        assert_eq!(view_of(&state).settings_tab, "general");
        assert!(view_of(&state).win.is_none());
    }

    /// 八个页签都被接受，未知页签不在表里。
    #[test]
    fn tab_list_matches_frontend() {
        assert_eq!(TABS.len(), 8);
        assert!(TABS.contains(&"data"));
        assert!(TABS.contains(&"noise"));
        assert!(!TABS.contains(&"unknown"));
    }
}
