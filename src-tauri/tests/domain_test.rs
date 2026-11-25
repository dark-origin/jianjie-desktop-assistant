//! domain 层的集成测试：只验证不与 Tauri、系统时钟耦合的行为。
//!
//! 三条用例分别锁定默认设置取值、JSON 往返的字段保真，以及前端导出的
//! 基准固件能被 Rust 结构完整反序列化。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, PopupPosition, Reminder, SharedData, ThemeMode,
};

/// 固件由 `tools/dump-seed.ts` 从 `createSeedState()` 导出，入库后不再改动。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

#[test]
fn default_config_matches_documented_values() {
    let config = AppConfig::default();

    assert_eq!(config.duration, 20);
    assert_eq!(config.position, PopupPosition::BottomRight);
    assert_eq!(config.theme_mode, ThemeMode::Light);
    assert_eq!(config.cue_volume, 60);
    assert_eq!(
        config.lock_hotkey,
        vec!["Ctrl".to_string(), "Alt".to_string(), "L".to_string()]
    );
    assert_eq!(config.snooze, vec![1, 3, 5, 10, 15]);
    assert_eq!(config.board_lines, 2);
}

#[test]
fn config_and_reminder_survive_json_round_trip() {
    let config = AppConfig::default();

    let text = serde_json::to_string(&config).expect("设置应能序列化为 JSON");
    let restored: AppConfig = serde_json::from_str(&text).expect("设置应能从 JSON 还原");

    assert_eq!(restored, config);

    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    let reminder = data
        .reminders_saved
        .first()
        .expect("基准固件里应有提醒")
        .clone();

    let text = serde_json::to_string(&reminder).expect("提醒应能序列化为 JSON");
    let restored: Reminder = serde_json::from_str(&text).expect("提醒应能从 JSON 还原");

    assert_eq!(restored, reminder);
}

#[test]
fn seed_fixture_deserializes() {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");

    assert_eq!(data.reminders_saved.len(), 5);
    let first = data.reminders_saved.first().expect("基准固件里应有提醒");
    assert_eq!(first.id, "r1");
    assert_eq!(first.advance, 300);

    assert_eq!(data.library.items.len(), 10);
    assert_eq!(data.library.default_video_id, Some("v1".to_string()));

    match &data.templates {
        serde_json::Value::Array(items) => assert_eq!(items.len(), 3),
        other => panic!("模板应透传为数组，实际为 {other}"),
    }
}
