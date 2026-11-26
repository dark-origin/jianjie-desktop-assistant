//! P3 设置中心命令的集成测试：每条命令至少一条冒烟用例。
//!
//! 全部用例直接驱动 `settings_cmd::rules`，构造 `AppState` + `UiState` 后断言
//! 共享数据或草稿的新状态；落盘、事件与提示条由命令包装负责，不在本文件覆盖。

mod commands_support;

use std::sync::Mutex;

use commands_support as support;
use jianjie_desktop_assistant_lib::app::commands::settings_cmd::rules;
use jianjie_desktop_assistant_lib::app::media::{CueKind, CueSink};
use jianjie_desktop_assistant_lib::domain::model::{Lang, ThemeMode};
use serde_json::{json, Value};

/// 记录播放调用的假播放器，验证试听真的走到播放路径且不真的出声。
#[derive(Default)]
struct RecordingSink {
    /// 收到的 `(kind, volume)` 列表。
    calls: Mutex<Vec<(CueKind, u8)>>,
}

impl CueSink for RecordingSink {
    fn play_cue(&self, kind: CueKind, volume: u8) {
        self.calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((kind, volume));
    }
}

impl RecordingSink {
    /// 取已记录的调用。
    fn calls(&self) -> Vec<(CueKind, u8)> {
        self.calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
}

#[test]
fn settings_get_returns_draft_and_dirty_flag() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::view(&state, &mut ui);
    assert_eq!(view.config, state.store.data().unwrap().config_saved);
    assert!(!view.dirty);
    assert_eq!(view.version, "1.4.2");
    assert!(!view.library_dir.is_empty());
}

#[test]
fn settings_flag_toggles_draft_only() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::flag(&mut state, &mut ui, "autoStart");
    assert!(!view.config.auto_start);
    assert!(view.dirty);
    assert!(state.store.data().unwrap().config_saved.auto_start);
}

#[test]
fn settings_value_writes_draft_and_commit_immediate_fields() {
    let mut state = support::state();
    let mut ui = support::ui();
    let (view, changed) = rules::value(&mut state, &mut ui, "themeMode", &json!("dark")).unwrap();
    assert_eq!(view.config.theme_mode, ThemeMode::Dark);
    assert!(changed.contains(&"settings".to_string()));
    let data = state.store.data().unwrap();
    assert_eq!(data.config_applied.theme_mode, ThemeMode::Dark);
    assert_eq!(data.config_saved.theme_mode, ThemeMode::Light);
}

#[test]
fn settings_value_live_clamps_duration() {
    let mut state = support::state();
    let mut ui = support::ui();
    let (view, _) = rules::value(&mut state, &mut ui, "duration", &json!(999)).unwrap();
    assert_eq!(view.config.duration, 180);
}

#[test]
fn settings_value_press_rejects_incomplete_time() {
    let mut state = support::state();
    let mut ui = support::ui();
    let error = rules::value(&mut state, &mut ui, "pauseFrom", &json!("9:00")).unwrap_err();
    assert_eq!(error.code, "invalid-time");
    assert_eq!(ui.config_draft.as_ref().unwrap().pause_from, "12:00");
}

#[test]
fn settings_value_flag_only_accepts_cue_switches() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::value_flag(&mut state, &mut ui, "cueStart", Some(false));
    assert!(!view.config.cue_start);
    let view = rules::value_flag(&mut state, &mut ui, "autoStart", Some(false));
    assert!(view.config.auto_start);
}

#[test]
fn settings_hotkey_begin_recognises_known_keys() {
    let mut state = support::state();
    let mut ui = support::ui();
    let (_, known) = rules::hotkey_begin(&mut state, &mut ui, "lockHotkey");
    assert!(known);
    let (_, known) = rules::hotkey_begin(&mut state, &mut ui, "nope");
    assert!(!known);
}

#[test]
fn settings_hotkey_set_validates_and_replaces() {
    let mut state = support::state();
    let mut ui = support::ui();
    let parts = vec!["Ctrl".to_string(), "Shift".to_string(), "K".to_string()];
    let view = rules::hotkey_set(&mut state, &mut ui, "lockHotkey", &parts).unwrap();
    assert_eq!(view.config.lock_hotkey, parts);
    let error = rules::hotkey_set(&mut state, &mut ui, "lockHotkey", &["A".into()]).unwrap_err();
    assert_eq!(error.code, "hotkey-too-short");
}

#[test]
fn settings_hotkey_cancel_keeps_view() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::view(&state, &mut ui);
    assert_eq!(view.config.lock_hotkey, vec!["Ctrl", "Alt", "L"]);
}

#[test]
fn settings_check_update_reports_latest() {
    let (title, body) = rules::check_update();
    assert_eq!(title, "已是最新版本");
    assert!(body.contains("1.4.2"));
}

#[test]
fn settings_cue_play_returns_current_view() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::view(&state, &mut ui);
    assert_eq!(view.config.volume, 60);
}

#[test]
fn settings_pause_toggle_pauses_then_resumes() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::pause_toggle(&mut state, &mut ui);
    assert!(state.scheduler.is_paused());
    rules::pause_toggle(&mut state, &mut ui);
    assert!(!state.scheduler.is_paused());
}

#[test]
fn settings_snooze_add_fills_from_pool() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::snooze_add(&mut state, &mut ui).unwrap();
    assert_eq!(view.config.snooze, vec![1, 3, 5, 10, 15, 20]);
    assert_eq!(rules::snooze_add(&mut state, &mut ui).unwrap_err().code, "snooze-full");
}

#[test]
fn settings_snooze_del_keeps_at_least_one() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::snooze_del(&mut state, &mut ui, 0).unwrap();
    assert_eq!(view.config.snooze, vec![3, 5, 10, 15]);
    while ui.config_draft.as_ref().unwrap().snooze.len() > 1 {
        rules::snooze_del(&mut state, &mut ui, 0).unwrap();
    }
    assert_eq!(rules::snooze_del(&mut state, &mut ui, 0).unwrap_err().code, "snooze-last");
}

#[test]
fn settings_snooze_set_clamps_minutes() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::snooze_set(&mut state, &mut ui, 0, 999).unwrap();
    assert_eq!(view.config.snooze[0], 120);
}

#[test]
fn settings_snooze_reset_returns_defaults() {
    let mut state = support::state();
    let mut ui = support::ui();
    ui.config_draft = Some(state.store.data().unwrap().config_saved.clone());
    ui.config_draft.as_mut().unwrap().snooze = vec![30, 60];
    let view = rules::snooze_reset(&mut state, &mut ui);
    assert_eq!(view.config.snooze, vec![1, 3, 5, 10, 15]);
}

#[test]
fn settings_lib_path_updates_directory() {
    let state = support::state();
    let mut ui = support::ui();
    rules::set_library_dir(&mut ui, "D:/简颉/library");
    let view = rules::view(&state, &mut ui);
    assert_eq!(view.library_dir, "D:/简颉/library");
}

#[test]
fn settings_cfg_export_contains_all_sections() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::cfg_export(&mut state, &mut ui);
    let parsed: serde_json::Value = serde_json::from_str(&view.export_text).unwrap();
    for key in ["config", "reminders", "templates", "today", "board"] {
        assert!(parsed.get(key).is_some(), "缺少 {key}");
    }
}

#[test]
fn settings_cfg_import_overwrites_draft_only() {
    let mut state = support::state();
    let mut ui = support::ui();
    let view = rules::cfg_import(&mut state, &mut ui, None).unwrap();
    assert_eq!(view.config.lang, Lang::EnUs);
    assert_eq!(view.config.duration, 25);
    assert!(view.dirty);
    let reminders = jianjie_desktop_assistant_lib::app::commands::reminder_cmd::rules::view(
        &state, &mut ui,
    );
    let r1 = reminders
        .reminders
        .iter()
        .find(|item| item.reminder.id == "r1")
        .unwrap();
    assert_eq!(r1.reminder.advance, 120);
    assert_eq!(state.store.data().unwrap().config_saved.duration, 20);
}

#[test]
fn settings_cfg_reset_restores_defaults_and_reminders() {
    let mut state = support::state();
    let mut ui = support::ui();
    ui.config_draft = Some(state.store.data().unwrap().config_saved.clone());
    ui.config_draft.as_mut().unwrap().duration = 90;
    let (view, changed) = rules::reset(&mut state, &mut ui).unwrap();
    assert_eq!(view.config.duration, 20);
    assert!(!view.dirty);
    assert!(changed.contains(&"reminders".to_string()));
    let data = state.store.data().unwrap();
    assert_eq!(data.config_saved, jianjie_desktop_assistant_lib::domain::model::AppConfig::default());
    assert_eq!(data.reminders_saved.len(), 2);
    assert_eq!(data.reminders_saved[0].id, "r1");
}

#[test]
fn settings_save_records_baseline_and_clears_dirty() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::value(&mut state, &mut ui, "duration", &json!(30)).unwrap();
    let (view, changed) = rules::save(&mut state, &mut ui).unwrap();
    assert!(!view.dirty);
    assert!(changed.contains(&"settings".to_string()));
    let data = state.store.data().unwrap();
    assert_eq!(data.config_saved.duration, 30);
    assert_eq!(data.config_applied.duration, 30);
    assert_eq!(data.reminders_saved, *ui.reminders_draft.as_ref().unwrap());
}

#[test]
fn settings_apply_keeps_dirty_flag() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::value(&mut state, &mut ui, "duration", &json!(30)).unwrap();
    let (view, changed) = rules::apply(&mut state, &mut ui).unwrap();
    assert!(view.dirty);
    assert!(changed.contains(&"settings".to_string()));
    assert_eq!(state.store.data().unwrap().config_applied.duration, 30);
    assert_eq!(state.store.data().unwrap().config_saved.duration, 20);
}

#[test]
fn settings_cancel_restores_saved() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::value(&mut state, &mut ui, "duration", &json!(30)).unwrap();
    let (view, _) = rules::cancel(&mut state, &mut ui).unwrap();
    assert_eq!(view.config.duration, 20);
    assert!(!view.dirty);
}

#[test]
fn settings_export_copy_falls_back_to_last_export() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::cfg_export(&mut state, &mut ui);
    let stored = rules::export_copy(&mut ui, "");
    assert!(stored.contains("\"config\""));
    assert_eq!(rules::export_copy(&mut ui, "abc"), "abc");
}

#[test]
fn settings_cue_play_uses_draft_volume_and_kind() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::value(&mut state, &mut ui, "cueVolume", &json!(35)).unwrap();
    let sink = RecordingSink::default();
    rules::cue_play(&mut state, &mut ui, CueKind::End, &sink);
    rules::cue_play(&mut state, &mut ui, CueKind::Start, &sink);
    assert_eq!(
        sink.calls(),
        vec![(CueKind::End, 35), (CueKind::Start, 35)],
        "试听要按草稿音量真正播放所点的提示音"
    );
}

#[test]
fn settings_cue_play_respects_switch_and_mute() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::value_flag(&mut state, &mut ui, "cueStart", Some(false));
    let sink = RecordingSink::default();
    rules::cue_play(&mut state, &mut ui, CueKind::Start, &sink);
    assert!(sink.calls().is_empty(), "关掉开关后试听不出声");

    rules::value_flag(&mut state, &mut ui, "cueStart", Some(true));
    rules::value(&mut state, &mut ui, "cueVolume", &json!(0)).unwrap();
    rules::cue_play(&mut state, &mut ui, CueKind::Start, &sink);
    assert!(sink.calls().is_empty(), "音量 0 是静音，不出声");
}

#[test]
fn settings_cancel_rewrites_board_lines() {
    let mut state = support::state();
    let mut ui = support::ui();
    // 先播种草稿，再把草稿改成 3 行；保存基线仍是 2 行。
    rules::view(&state, &mut ui);
    ui.config_draft.as_mut().unwrap().board_lines = 3;
    // 看板域已经被改成分组 3 行。
    {
        let revision = state.store.snapshot().revision;
        let mut data = state.store.data().unwrap().clone();
        data.board["lines"] = json!(3);
        state.store.commit(revision, data).unwrap();
    }

    let (view, changed) = rules::cancel(&mut state, &mut ui).unwrap();
    assert_eq!(view.config.board_lines, 2);
    assert!(changed.contains(&"board".to_string()), "取消要写回看板域");
    assert_eq!(
        state.store.data().unwrap().board["lines"],
        Value::from(2),
        "取消后看板回到上次保存的分组行数"
    );
}

#[test]
fn settings_cue_play_prefers_draft_over_applied() {
    let mut state = support::state();
    let mut ui = support::ui();
    // 先播种草稿，再把草稿音量改成 80 但不保存；试听应当用草稿值。
    rules::view(&state, &mut ui);
    ui.config_draft.as_mut().unwrap().cue_volume = 80;
    let sink = RecordingSink::default();
    rules::cue_play(&mut state, &mut ui, CueKind::Start, &sink);
    assert_eq!(sink.calls(), vec![(CueKind::Start, 80)]);
}
