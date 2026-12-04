//! 全局快捷键：把设置里的四组组合键注册到系统，并路由到同一个动作分发器。
//!
//! 组合键字符串按 `global-hotkey` 的语法拼：修饰键在前、主键在后，用 `+` 连接。
//! 注册失败时回退到默认组合并提示一次，避免用户改了冲突组合键后热键彻底失效。

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::domain::model::AppConfig;

/// 四组快捷键的标识与默认组合。
pub const GROUPS: [(&str, &str); 5] = [
    ("lock", "Ctrl+Alt+L"),
    ("pause", "Ctrl+Alt+P"),
    ("board", "Ctrl+Alt+B"),
    ("task", "Ctrl+Alt+T"),
    ("settings", "Ctrl+Alt+S"),
];

/// 把设置里的数组组合成 `Ctrl+Alt+L` 形式的字符串。
pub fn combo_of(keys: &[String]) -> String {
    keys.iter()
        .map(|key| match key.as_str() {
            "Control" | "Ctrl" | "control" => "Ctrl".to_string(),
            "Cmd" | "Command" | "Win" | "Meta" | "Super" => "Super".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<String>>()
        .join("+")
}

/// 取某组的默认组合。
pub fn default_combo(key: &str) -> &'static str {
    GROUPS
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, combo)| *combo)
        .unwrap_or("Ctrl+Alt+L")
}

/// 取某组在设置里的当前组合。
fn configured(config: &AppConfig, key: &str) -> String {
    let keys = match key {
        "lock" => &config.lock_hotkey,
        "pause" => &config.pause_hotkey,
        "board" => &config.board_hotkey,
        "task" => &config.task_hotkey,
        "settings" => &config.settings_hotkey,
        _ => &config.lock_hotkey,
    };
    combo_of(keys)
}

/// 重新注册四组快捷键。
///
/// 先全部注销再逐个注册；某组失败时改试默认组合，仍失败就写日志并推一条提示条。
pub fn rebind(app: &AppHandle, config: &AppConfig) {
    let manager = app.global_shortcut();
    if let Err(err) = manager.unregister_all() {
        eprintln!("[hotkeys] 注销旧热键失败：{err}");
    }
    for (key, _) in GROUPS {
        let wanted = configured(config, key);
        match manager.register(wanted.as_str()) {
            Ok(()) => continue,
            Err(err) => {
                let fallback = default_combo(key);
                eprintln!("[hotkeys] 组合键 {wanted} 注册失败（{err}），改试 {fallback}");
                if manager.register(fallback).is_ok() {
                    continue;
                }
                eprintln!("[hotkeys] 回退组合键 {fallback} 仍失败，本组热键不可用");
                crate::app::engine::notify_hotkey_conflict(app, &wanted);
            }
        }
    }
}

/// 把按下时拿到的事件组合键反查成组标识。
///
/// 比较的是解析后的 [`Shortcut`] 而不是字符串：插件上报的 `into_string()`
/// 是 `control+alt+KeyL` 这类规范写法，与设置里的 `Ctrl+Alt+L` 永远不相等。
/// 先比设置里当前的组合，再比默认组合：回退注册时按下的是默认组合，也要能命中。
pub fn key_for(app: &AppHandle, pressed: &Shortcut) -> Option<&'static str> {
    let config = app
        .try_state::<std::sync::Mutex<crate::app::state::AppState>>()
        .map(|manager| crate::app::engine::config_of(&crate::app::state::lock(&manager)))
        .unwrap_or_default();
    GROUPS
        .iter()
        .find(|(name, _)| {
            let current = configured(&config, name);
            parse_combo(&current).as_ref() == Some(pressed)
                || parse_combo(default_combo(name)).as_ref() == Some(pressed)
        })
        .map(|(name, _)| *name)
}

/// 把组合键字符串解析成插件认识的结构；语法非法时返回 `None`。
fn parse_combo(combo: &str) -> Option<Shortcut> {
    combo.parse::<Shortcut>().ok()
}

/// 把一次按键路由到动作分发器。
///
/// 参数是组标识：`lock`、`pause`、`board`、`task`。
pub fn dispatch(app: &AppHandle, key: &str) {
    crate::app::engine::handle_hotkey(app, key);
}
