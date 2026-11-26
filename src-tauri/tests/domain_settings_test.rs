//! 设置域规则（`domain::settings`）的集成测试。
//!
//! 用例从模块内嵌单测原样迁出，测试逻辑与断言未改动，只把 `use super::*`
//! 换成对 `jianjie_desktop_assistant_lib::domain` 的显式引用。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Lang, PopupPosition, Reminder, ReminderKind, ReminderMode, ThemeMode,
};
use jianjie_desktop_assistant_lib::domain::reminder;
use jianjie_desktop_assistant_lib::domain::settings::{
    apply, cancel, default_snooze, export_text, is_dirty, is_hhmm, normalize_config, parse_import,
    reset, save, set_flag, set_hotkey, snooze_add, snooze_remove, snooze_reset, snooze_set,
    snap_volume, sync_video_id, toggle_flag, validate_config, write_value, FlagKey, HotkeyKey,
    SettingValue, SettingsExport, DEFAULT_DURATION_MINUTES, MAX_BOARD_LINES, MAX_DURATION_MINUTES,
    MAX_SNOOZE_OPTIONS, MIN_DURATION_MINUTES,
};
use serde_json::Value;

fn sample_config() -> AppConfig {
    AppConfig::default()
}

fn sample_reminder(id: &str) -> Reminder {
    reminder::create(id.to_string(), ReminderKind::Lock)
}

#[test]
fn hhmm_accepts_two_digit_times_only() {
    assert!(is_hhmm("00:00"));
    assert!(is_hhmm("23:59"));
    assert!(!is_hhmm("9:00"));
    assert!(!is_hhmm("24:00"));
    assert!(!is_hhmm("12:60"));
    assert!(!is_hhmm(""));
}

#[test]
fn toggle_flips_each_flag() {
    let mut config = sample_config();
    toggle_flag(&mut config, FlagKey::AutoStart);
    assert!(!config.auto_start);
    toggle_flag(&mut config, FlagKey::PauseWindow);
    assert!(config.pause_window);
    toggle_flag(&mut config, FlagKey::CueStart);
    assert!(!config.cue_start);
    toggle_flag(&mut config, FlagKey::CueEnd);
    assert!(!config.cue_end);
}

#[test]
fn turning_off_auto_start_clears_tray_only() {
    let mut config = sample_config();
    assert!(config.tray_only, "默认启动后只在托盘");

    set_flag(&mut config, FlagKey::AutoStart, false);
    assert!(!config.tray_only, "关掉开机自启要级联关掉托盘项");

    set_flag(&mut config, FlagKey::AutoStart, true);
    assert!(!config.tray_only, "重新打开自启不自动恢复托盘项");

    set_flag(&mut config, FlagKey::AutoStart, false);
    set_flag(&mut config, FlagKey::TrayOnly, true);
    assert!(!config.tray_only, "开机自启关着时托盘项不能打开");
}

#[test]
fn tray_only_requires_auto_start_on_import() {
    let mut config = sample_config();
    config.auto_start = false;
    config.tray_only = true;
    let error = validate_config(&config).unwrap_err();
    assert_eq!(error.code, "tray-only-requires-autostart");
    config.tray_only = false;
    validate_config(&config).expect("关掉托盘项后配置合法");
}

#[test]
fn duration_is_clamped_to_1_180() {
    let mut draft = sample_config();
    let mut applied = sample_config();
    write_value(&mut draft, &mut applied, SettingValue::Duration(0)).unwrap();
    assert_eq!(draft.duration, MIN_DURATION_MINUTES);
    write_value(&mut draft, &mut applied, SettingValue::Duration(181)).unwrap();
    assert_eq!(draft.duration, MAX_DURATION_MINUTES);
    write_value(&mut draft, &mut applied, SettingValue::Duration(30)).unwrap();
    assert_eq!(draft.duration, 30);
}

#[test]
fn volume_snaps_to_step_five_and_clamps() {
    assert_eq!(snap_volume(-3), 0);
    assert_eq!(snap_volume(2), 0);
    assert_eq!(snap_volume(53), 55);
    assert_eq!(snap_volume(103), 100);
    assert_eq!(snap_volume(100), 100);
    let mut draft = sample_config();
    let mut applied = sample_config();
    write_value(&mut draft, &mut applied, SettingValue::Volume(53)).unwrap();
    assert_eq!(draft.volume, 55);
    write_value(&mut draft, &mut applied, SettingValue::CueVolume(999)).unwrap();
    assert_eq!(draft.cue_volume, 100);
}

#[test]
fn pause_window_rejects_incomplete_time() {
    let mut config = sample_config();
    let mut applied = sample_config();
    let error = write_value(
        &mut config,
        &mut applied,
        SettingValue::PauseFrom("9:00".into()),
    )
    .unwrap_err();
    assert_eq!(error.code, "invalid-time");
    write_value(
        &mut config,
        &mut applied,
        SettingValue::PauseFrom("22:00".into()),
    )
    .unwrap();
    assert_eq!(config.pause_from, "22:00");
}

#[test]
fn theme_and_position_apply_immediately() {
    let mut draft = sample_config();
    let mut applied = sample_config();
    write_value(
        &mut draft,
        &mut applied,
        SettingValue::ThemeMode(ThemeMode::Dark),
    )
    .unwrap();
    assert_eq!(applied.theme_mode, ThemeMode::Dark);
    write_value(
        &mut draft,
        &mut applied,
        SettingValue::Position(PopupPosition::TopLeft),
    )
    .unwrap();
    assert_eq!(applied.position, PopupPosition::TopLeft);
    write_value(&mut draft, &mut applied, SettingValue::Lang(Lang::EnUs)).unwrap();
    assert_eq!(draft.lang, Lang::EnUs);
    assert_eq!(applied.lang, Lang::ZhCn);
}

#[test]
fn hotkey_requires_modifier_and_two_keys() {
    let mut config = sample_config();
    let ok = vec!["Ctrl".to_string(), "Alt".to_string(), "K".to_string()];
    set_hotkey(&mut config, HotkeyKey::Lock, &ok).unwrap();
    assert_eq!(config.lock_hotkey, ok);

    let error = set_hotkey(&mut config, HotkeyKey::Lock, &["Ctrl".to_string()]).unwrap_err();
    assert_eq!(error.code, "hotkey-too-short");

    let error = set_hotkey(
        &mut config,
        HotkeyKey::Pause,
        &["A".to_string(), "B".to_string()],
    )
    .unwrap_err();
    assert_eq!(error.code, "hotkey-modifier");

    let error = set_hotkey(
        &mut config,
        HotkeyKey::Board,
        &["Ctrl".to_string(), " ".to_string()],
    )
    .unwrap_err();
    assert_eq!(error.code, "hotkey-empty");
}

#[test]
fn snooze_add_fills_from_pool_until_six() {
    let mut config = sample_config();
    config.snooze = default_snooze();
    snooze_add(&mut config).unwrap();
    assert_eq!(config.snooze, vec![1, 3, 5, 10, 15, 20]);
    let error = snooze_add(&mut config).unwrap_err();
    assert_eq!(error.code, "snooze-full");
    assert_eq!(config.snooze.len(), MAX_SNOOZE_OPTIONS);
}

#[test]
fn snooze_remove_keeps_at_least_one() {
    let mut config = sample_config();
    config.snooze = vec![5];
    let error = snooze_remove(&mut config, 0).unwrap_err();
    assert_eq!(error.code, "snooze-last");
    assert_eq!(config.snooze, vec![5]);

    let error = snooze_remove(&mut config, 3).unwrap_err();
    assert_eq!(error.code, "snooze-index");

    config.snooze = vec![1, 3, 5];
    snooze_remove(&mut config, 1).unwrap();
    assert_eq!(config.snooze, vec![1, 5]);
}

#[test]
fn snooze_set_clamps_to_1_120() {
    let mut config = sample_config();
    snooze_set(&mut config, 0, 0).unwrap();
    assert_eq!(config.snooze[0], 1);
    snooze_set(&mut config, 0, 999).unwrap();
    assert_eq!(config.snooze[0], 120);
    let error = snooze_set(&mut config, 99, 10).unwrap_err();
    assert_eq!(error.code, "snooze-index");
}

#[test]
fn snooze_reset_returns_defaults() {
    let mut config = sample_config();
    config.snooze = vec![30, 60];
    snooze_reset(&mut config);
    assert_eq!(config.snooze, default_snooze());
}

#[test]
fn dirty_tracks_config_and_reminders_only() {
    let saved = sample_config();
    let mut draft = sample_config();
    let reminders = vec![sample_reminder("r1")];
    let reminders_saved = reminders.clone();
    assert!(!is_dirty(&draft, &saved, &reminders, &reminders_saved));

    draft.volume = 80;
    assert!(is_dirty(&draft, &saved, &reminders, &reminders_saved));
    draft.volume = 60;
    assert!(!is_dirty(&draft, &saved, &reminders, &reminders_saved));

    let mut changed = reminders.clone();
    changed[0].name = "改名".into();
    assert!(is_dirty(&draft, &saved, &changed, &reminders_saved));
}

#[test]
fn save_records_draft_and_clears_dirty() {
    let mut draft = sample_config();
    draft.duration = 45;
    let mut saved = sample_config();
    let mut applied = sample_config();
    let reminders = vec![sample_reminder("r1")];
    let mut reminders_saved = Vec::new();

    save(&draft, &mut saved, &mut applied, &reminders, &mut reminders_saved);
    assert_eq!(saved.duration, 45);
    assert_eq!(applied.duration, 45);
    assert_eq!(reminders_saved, reminders);
    assert!(!is_dirty(&draft, &saved, &reminders, &reminders_saved));
}

#[test]
fn apply_keeps_saved_and_dirty_flag() {
    let mut draft = sample_config();
    draft.duration = 45;
    let saved = sample_config();
    let mut applied = sample_config();
    apply(&draft, &mut applied);
    assert_eq!(applied.duration, 45);
    assert_eq!(saved.duration, DEFAULT_DURATION_MINUTES);
    assert!(is_dirty(&draft, &saved, &[], &[]));
}

#[test]
fn cancel_restores_saved_config_reminders_and_board_lines() {
    let saved = AppConfig {
        duration: 25,
        board_lines: 3,
        ..sample_config()
    };
    let mut draft = sample_config();
    draft.duration = 90;
    let mut applied = sample_config();
    applied.duration = 90;
    let reminders_saved = vec![sample_reminder("r1")];
    let mut reminders = Vec::new();

    let outcome = cancel(&saved, &mut draft, &mut applied, &reminders_saved, &mut reminders);
    assert_eq!(draft, saved);
    assert_eq!(applied, saved);
    assert_eq!(reminders, reminders_saved);
    assert_eq!(outcome.board_lines, 3);
    assert!(!is_dirty(&draft, &saved, &reminders, &reminders_saved));
}

#[test]
fn reset_restores_defaults_without_touching_board_or_library() {
    let defaults = AppConfig {
        duration: 20,
        board_lines: 2,
        ..sample_config()
    };
    let baseline = vec![sample_reminder("r1")];
    let mut saved = sample_config();
    saved.duration = 90;
    let mut draft = sample_config();
    draft.duration = 90;
    let mut applied = sample_config();
    applied.duration = 90;
    let mut reminders = vec![sample_reminder("r9")];
    let mut reminders_saved = vec![sample_reminder("r9")];

    reset(
        &defaults,
        &baseline,
        &mut saved,
        &mut draft,
        &mut applied,
        &mut reminders,
        &mut reminders_saved,
    );
    assert_eq!(saved, defaults);
    assert_eq!(draft, defaults);
    assert_eq!(applied, defaults);
    assert_eq!(reminders, baseline);
    assert_eq!(reminders_saved, baseline);
    assert!(!is_dirty(&draft, &saved, &reminders, &reminders_saved));
}

#[test]
fn sync_video_id_writes_all_three_copies() {
    let mut saved = sample_config();
    let mut draft = sample_config();
    let mut applied = sample_config();
    sync_video_id(&mut saved, &mut draft, &mut applied, "v9");
    assert_eq!(saved.video_id, "v9");
    assert_eq!(draft.video_id, "v9");
    assert_eq!(applied.video_id, "v9");
}

#[test]
fn export_contains_all_five_sections() {
    let value = serde_json::json!({ "lane": [] });
    let text = export_text(&sample_config(), &[], &value, &value, &value).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    for key in ["config", "reminders", "templates", "today", "board"] {
        assert!(parsed.get(key).is_some(), "缺少 {key}");
    }
}

#[test]
fn import_roundtrip_and_normalization() {
    let value = serde_json::json!({ "lanes": [] });
    let mut config = sample_config();
    config.volume = 53;
    config.duration = 0;
    let reminders = vec![sample_reminder("r1")];
    let text = export_text(&config, &reminders, &value, &value, &value).unwrap();

    let payload = parse_import(&text).unwrap();
    assert_eq!(payload.config.volume, 55);
    assert_eq!(payload.config.duration, 1);
    assert_eq!(payload.reminders, reminders);
}

#[test]
fn import_rejects_broken_text_and_bad_values() {
    let error = parse_import("not json").unwrap_err();
    assert_eq!(error.code, "invalid-import");

    let mut config = sample_config();
    config.lock_hotkey = vec!["A".into(), "B".into()];
    let text = serde_json::to_string(&SettingsExport {
        config,
        reminders: Vec::new(),
        templates: Value::Null,
        today: Value::Null,
        board: Value::Null,
    })
    .unwrap();
    let error = parse_import(&text).unwrap_err();
    assert_eq!(error.code, "hotkey-modifier");
}

#[test]
fn validate_config_catches_each_boundary() {
    let mut config = sample_config();
    validate_config(&config).unwrap();

    config.board_lines = 4;
    assert_eq!(validate_config(&config).unwrap_err().code, "board-lines");
    config.board_lines = 2;

    config.snooze = vec![5, 1];
    assert_eq!(validate_config(&config).unwrap_err().code, "snooze-invalid");
    config.snooze = default_snooze();

    config.pause_to = "7:30".into();
    assert_eq!(validate_config(&config).unwrap_err().code, "invalid-time");
    config.pause_to = "13:30".into();

    config.volume = 57;
    assert_eq!(validate_config(&config).unwrap_err().code, "volume-step");
}

#[test]
fn normalize_config_clamps_numeric_fields() {
    let mut config = AppConfig {
        duration: 999,
        volume: 53,
        cue_volume: 102,
        board_lines: 9,
        snooze: vec![130, 0, 5, 5, 7, 9, 11, 13],
        ..sample_config()
    };
    normalize_config(&mut config);
    assert_eq!(config.duration, MAX_DURATION_MINUTES);
    assert_eq!(config.volume, 55);
    assert_eq!(config.cue_volume, 100);
    assert_eq!(config.board_lines, MAX_BOARD_LINES);
    assert_eq!(config.snooze, vec![1, 5, 7, 9, 11, 13]);
}

#[test]
fn reminder_defaults_are_usable() {
    let lock = sample_reminder("r1");
    assert_eq!(lock.kind, ReminderKind::Lock);
    assert_eq!(lock.mode, ReminderMode::Interval);
    assert_eq!(lock.gap, 60);
    assert_eq!(lock.advance, 60);
}
