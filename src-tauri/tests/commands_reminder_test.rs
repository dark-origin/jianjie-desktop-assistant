//! P3 提醒管理命令的集成测试：每条命令至少一条冒烟用例。

mod commands_support;

use commands_support as support;
use jianjie_desktop_assistant_lib::app::commands::reminder_cmd::rules;
use jianjie_desktop_assistant_lib::domain::model::{ReminderKind, ReminderMode, SessionKind};
use serde_json::json;

#[test]
fn reminders_get_returns_list_and_selection() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::view(&state, &mut ui);
    assert_eq!(view.reminders.len(), 2);
    assert_eq!(view.selected_id, "r1");
    assert!(view.can_delete_selected);
    assert_eq!(view.videos.len(), 2);
    assert_eq!(view.backgrounds.len(), 2);
    assert_eq!(view.reminders[0].kind_label, "锁屏");
}

#[test]
fn rem_select_changes_selection() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::select(&state, &mut ui, "r2");
    assert_eq!(view.selected_id, "r2");
    let view = rules::select(&state, &mut ui, "missing");
    assert_eq!(view.selected_id, "r2");
}

#[test]
fn rem_on_toggles_enabled() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::toggle(&state, &mut ui, "r1");
    assert!(!view.reminders[0].reminder.enabled);
}

#[test]
fn rem_add_appends_and_selects_new_reminder() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::add(&state, &mut ui, ReminderKind::Lock);
    assert_eq!(view.reminders.len(), 3);
    let added = view.reminders.last().unwrap();
    assert_eq!(added.reminder.kind, ReminderKind::Lock);
    assert_eq!(view.selected_id, added.reminder.id);
}

#[test]
fn rem_del_removes_and_guards_last_one() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::del(&state, &mut ui, "r1").unwrap();
    assert_eq!(view.reminders.len(), 1);
    assert_eq!(view.selected_id, "r2");
    assert!(!view.can_delete_selected);
    assert_eq!(
        rules::del(&state, &mut ui, "r2").unwrap_err().code,
        "reminder-last"
    );
}

#[test]
fn rem_seg_switches_mode_and_clears_window() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::set_mode(&state, &mut ui, "r1", "fixed");
    assert_eq!(view.reminders[0].reminder.mode, ReminderMode::Fixed);
    assert!(view.reminders[0].reminder.from.is_empty());
}

#[test]
fn rem_time_add_appends_default_time() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::time_add(&state, &mut ui, "r1").unwrap();
    assert_eq!(view.reminders[0].reminder.times.len(), 2);
    assert_eq!(view.reminders[0].reminder.times[1], "12:00");
}

#[test]
fn rem_time_del_removes_time_point() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::time_del(&state, &mut ui, "r1", 0).unwrap();
    assert!(view.reminders[0].reminder.times.is_empty());
    assert_eq!(
        rules::time_del(&state, &mut ui, "r1", 0).unwrap_err().code,
        "time-index"
    );
}

#[test]
fn rem_time_rewrites_time_point() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::time_set(&state, &mut ui, "r1", 0, "08:30").unwrap();
    assert_eq!(view.reminders[0].reminder.times[0], "08:30");
    assert_eq!(
        rules::time_set(&state, &mut ui, "r1", 0, "8:30")
            .unwrap_err()
            .code,
        "invalid-time"
    );
}

#[test]
fn rem_field_writes_title_and_gap() {
    let state = support::state();
    let mut ui = support::ui();
    let long = "长".repeat(60);
    let view = rules::field(&state, &mut ui, "r1", "title", &json!(long)).unwrap();
    assert_eq!(view.reminders[0].reminder.title.chars().count(), 48);
    let view = rules::field(&state, &mut ui, "r1", "gap", &json!(999)).unwrap();
    assert_eq!(view.reminders[0].reminder.gap, 180);
}

#[test]
fn rem_var_inserts_remaining_placeholder() {
    let state = support::state();
    let mut ui = support::ui();
    rules::insert_var(&state, &mut ui, "r1", 0);
    assert!(
        ui.config_draft
            .as_ref()
            .expect("设置草稿应存在")
            .pre_body
            .starts_with("{remaining}"),
        "剩余时间占位符写入锁屏设置的预提醒正文"
    );
}

#[test]
fn rem_preview_builds_prelock_request() {
    let state = support::state();
    let mut ui = support::ui();
    let request = rules::preview_request(&state, &mut ui, "r1").unwrap();
    assert_eq!(request.kind, SessionKind::Prelock);
    assert_eq!(request.reminder_id.as_deref(), Some("r1"));
    assert!(request.reminder.is_some());
    assert!(rules::preview_request(&state, &mut ui, "missing").is_none());
}

#[test]
fn rem_lock_preview_builds_lock_request() {
    let state = support::state();
    let mut ui = support::ui();
    let request = rules::lock_preview_request(&state, &mut ui, "r2").unwrap();
    assert_eq!(request.kind, SessionKind::Lock);
    assert!(request.form.is_none());
}
