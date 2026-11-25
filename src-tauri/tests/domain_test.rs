//! domain 层的集成测试：只验证不依赖 Tauri 的行为。

use jianjie_desktop_assistant_lib::domain::markdown::{INDENT_WIDTH, MAX_TASK_LEVEL};
use jianjie_desktop_assistant_lib::domain::settings::{PopupPosition, Settings, ThemeMode};

#[test]
fn default_settings_match_documented_values() {
    let settings = Settings::default();

    assert_eq!(settings.theme, ThemeMode::Light);
    assert_eq!(settings.rest_minutes, 20);
    assert_eq!(settings.cue_volume, 60);
    assert_eq!(settings.popup_position, PopupPosition::BottomRight);
}

#[test]
fn settings_survive_json_round_trip() {
    let settings = Settings::default();

    let text = serde_json::to_string(&settings).expect("设置应能序列化为 JSON");
    let restored: Settings = serde_json::from_str(&text).expect("设置应能从 JSON 还原");

    assert_eq!(restored, settings);
}

#[test]
fn markdown_indent_matches_three_level_limit() {
    assert_eq!(INDENT_WIDTH, 2);
    assert_eq!(MAX_TASK_LEVEL, 3);
}
