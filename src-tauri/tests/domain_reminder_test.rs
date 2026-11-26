//! 提醒域规则（`domain::reminder`）的集成测试。
//!
//! 用例从模块内嵌单测原样迁出，测试逻辑与断言未改动，只把 `use super::*`
//! 换成对 `jianjie_desktop_assistant_lib::domain` 的显式引用。

use jianjie_desktop_assistant_lib::domain::model::{
    DurationUnit, Reminder, ReminderKind, ReminderMode,
};
use jianjie_desktop_assistant_lib::domain::pick::{NO_VIDEO, RANDOM_CONTENT};
use jianjie_desktop_assistant_lib::domain::reminder::{
    add_time, create, find, find_mut, insert_remaining, normalize, remove, remove_time, set_field,
    set_mode, set_time, set_unit, title_len, truncate_title, validate, DurationField, ReminderField,
    DEFAULT_INTERVAL_FROM, DEFAULT_INTERVAL_TO, DEFAULT_POPUP_HOLD, MAX_ADVANCE_SEC,
    MAX_GAP_MINUTES, MAX_TITLE_CHARS, MIN_GAP_MINUTES, POPUP_HOLD_OPTIONS, REMAINING_VAR,
};

fn sample(kind: ReminderKind) -> Reminder {
    create("r1".to_string(), kind)
}

#[test]
fn create_fills_lock_and_popup_defaults() {
    let lock = sample(ReminderKind::Lock);
    assert_eq!(lock.name, "新锁屏提醒");
    assert_eq!(lock.gap, 60);
    assert_eq!(lock.advance, 60);
    assert_eq!(lock.times, vec!["12:00".to_string()]);
    assert_eq!(lock.popup_hold, DEFAULT_POPUP_HOLD);
    assert!(lock.show_video);

    let popup = sample(ReminderKind::Popup);
    assert_eq!(popup.name, "新提醒");
    assert_eq!(popup.gap, 45);
    assert_eq!(popup.advance, 0);
    assert_eq!(popup.times, vec!["10:00".to_string()]);
    assert_eq!(popup.pre_body, "");
}

#[test]
fn gap_is_clamped_to_5_180_across_units() {
    let mut reminder = sample(ReminderKind::Lock);
    set_field(&mut reminder, ReminderField::Gap(3)).unwrap();
    assert_eq!(reminder.gap, MIN_GAP_MINUTES);

    set_field(&mut reminder, ReminderField::Gap(181)).unwrap();
    assert_eq!(reminder.gap, MAX_GAP_MINUTES);

    reminder.gap_unit = Some(DurationUnit::Sec);
    set_field(&mut reminder, ReminderField::Gap(600)).unwrap();
    assert_eq!(reminder.gap, 10);

    reminder.gap_unit = Some(DurationUnit::Hour);
    set_field(&mut reminder, ReminderField::Gap(5)).unwrap();
    assert_eq!(reminder.gap, MAX_GAP_MINUTES);
}

#[test]
fn advance_is_clamped_to_3600_seconds() {
    let mut reminder = sample(ReminderKind::Lock);
    reminder.advance_unit = Some(DurationUnit::Min);
    set_field(&mut reminder, ReminderField::Advance(70)).unwrap();
    assert_eq!(reminder.advance, MAX_ADVANCE_SEC);

    reminder.advance_unit = Some(DurationUnit::Sec);
    set_field(&mut reminder, ReminderField::Advance(3600)).unwrap();
    assert_eq!(reminder.advance, MAX_ADVANCE_SEC);

    reminder.advance_unit = Some(DurationUnit::Hour);
    set_field(&mut reminder, ReminderField::Advance(2)).unwrap();
    assert_eq!(reminder.advance, MAX_ADVANCE_SEC);
}

#[test]
fn hour_unit_falls_back_when_not_divisible() {
    let mut reminder = sample(ReminderKind::Lock);
    reminder.gap = 61;
    set_unit(&mut reminder, DurationField::Gap, DurationUnit::Hour);
    assert_eq!(reminder.gap_unit, Some(DurationUnit::Min));

    reminder.gap = 120;
    set_unit(&mut reminder, DurationField::Gap, DurationUnit::Hour);
    assert_eq!(reminder.gap_unit, Some(DurationUnit::Hour));

    reminder.advance = 3600;
    set_unit(&mut reminder, DurationField::Advance, DurationUnit::Hour);
    assert_eq!(reminder.advance_unit, Some(DurationUnit::Hour));

    reminder.advance = 1200;
    set_unit(&mut reminder, DurationField::Advance, DurationUnit::Hour);
    assert_eq!(reminder.advance_unit, Some(DurationUnit::Min));
}

#[test]
fn mode_switch_keeps_or_clears_window() {
    let mut reminder = sample(ReminderKind::Lock);
    set_mode(&mut reminder, ReminderMode::Fixed);
    assert_eq!(reminder.mode, ReminderMode::Fixed);
    assert!(reminder.from.is_empty());
    assert!(reminder.to.is_empty());

    set_mode(&mut reminder, ReminderMode::Interval);
    assert_eq!(reminder.from, DEFAULT_INTERVAL_FROM);
    assert_eq!(reminder.to, DEFAULT_INTERVAL_TO);
}

#[test]
fn time_points_are_validated() {
    let mut reminder = sample(ReminderKind::Lock);
    reminder.times.clear();
    let index = add_time(&mut reminder);
    assert_eq!(index, 0);
    assert_eq!(reminder.times, vec!["12:00".to_string()]);

    set_time(&mut reminder, 0, "23:59").unwrap();
    assert_eq!(reminder.times[0], "23:59");
    assert_eq!(
        set_time(&mut reminder, 0, "24:00").unwrap_err().code,
        "invalid-time"
    );
    assert_eq!(
        set_time(&mut reminder, 1, "10:00").unwrap_err().code,
        "time-index"
    );

    reminder.times.clear();
    assert_eq!(
        remove_time(&mut reminder, 0).unwrap_err().code,
        "time-index"
    );
    reminder.times = vec!["08:00".to_string(), "09:00".to_string()];
    remove_time(&mut reminder, 0).unwrap();
    assert_eq!(reminder.times, vec!["09:00".to_string()]);
}

#[test]
fn title_truncates_at_48_chars() {
    let long = "字".repeat(50);
    assert_eq!(truncate_title(&long).chars().count(), MAX_TITLE_CHARS);
    let mut reminder = sample(ReminderKind::Lock);
    set_field(&mut reminder, ReminderField::Title(long)).unwrap();
    assert_eq!(title_len(&reminder.title), MAX_TITLE_CHARS);
    assert_eq!(title_len("ab字"), 3);
}

#[test]
fn insert_remaining_respects_char_boundaries() {
    let mut reminder = sample(ReminderKind::Lock);
    reminder.pre_body = "还有就要休息了".to_string();
    let caret = insert_remaining(&mut reminder, 2);
    assert_eq!(reminder.pre_body, "还有{remaining}就要休息了");
    assert_eq!(caret, 2 + REMAINING_VAR.chars().count());

    let end = insert_remaining(&mut reminder, 999);
    assert!(reminder.pre_body.ends_with(REMAINING_VAR));
    assert_eq!(end, reminder.pre_body.chars().count());
}

#[test]
fn popup_hold_accepts_only_four_options() {
    let mut reminder = sample(ReminderKind::Popup);
    for option in POPUP_HOLD_OPTIONS {
        set_field(&mut reminder, ReminderField::PopupHold(option)).unwrap();
        assert_eq!(reminder.popup_hold, option);
    }
    assert_eq!(
        set_field(&mut reminder, ReminderField::PopupHold(15))
            .unwrap_err()
            .code,
        "invalid-popup-hold"
    );
}

#[test]
fn kind_cannot_be_changed() {
    let mut reminder = sample(ReminderKind::Lock);
    let error = set_field(&mut reminder, ReminderField::Kind(ReminderKind::Popup)).unwrap_err();
    assert_eq!(error.code, "kind-immutable");
    assert_eq!(reminder.kind, ReminderKind::Lock);
}

#[test]
fn content_video_maps_special_values() {
    let mut reminder = sample(ReminderKind::Lock);
    set_field(&mut reminder, ReminderField::ContentVideo("none".into())).unwrap();
    assert!(!reminder.show_video);
    assert_eq!(reminder.content_video, NO_VIDEO);

    set_field(&mut reminder, ReminderField::ContentVideo(String::new())).unwrap();
    assert!(reminder.show_video);
    assert_eq!(reminder.content_video, RANDOM_CONTENT);

    set_field(&mut reminder, ReminderField::ContentVideo("v3".into())).unwrap();
    assert_eq!(reminder.content_video, "v3");
}

#[test]
fn delete_protects_last_reminder() {
    let mut list = vec![sample(ReminderKind::Lock)];
    assert_eq!(remove(&mut list, "r1").unwrap_err().code, "reminder-last");
    assert_eq!(
        remove(&mut list, "nope").unwrap_err().code,
        "reminder-not-found"
    );

    list.push(create("r2".to_string(), ReminderKind::Popup));
    remove(&mut list, "r1").unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "r2");
}

#[test]
fn normalize_repairs_legacy_values() {
    let mut reminder = sample(ReminderKind::Popup);
    reminder.gap = 100;
    reminder.advance = 9999;
    reminder.popup_hold = 7;
    reminder.title = "字".repeat(60);
    reminder.times = vec!["9:00".into(), "10:00".into(), "25:00".into()];
    reminder.content_video.clear();
    reminder.content_bg.clear();
    reminder.gap_unit = Some(DurationUnit::Hour);

    normalize(&mut reminder);
    assert_eq!(reminder.gap, 100);
    assert_eq!(reminder.advance, MAX_ADVANCE_SEC);
    assert_eq!(reminder.popup_hold, DEFAULT_POPUP_HOLD);
    assert_eq!(title_len(&reminder.title), MAX_TITLE_CHARS);
    assert_eq!(reminder.times, vec!["10:00".to_string()]);
    assert_eq!(reminder.content_video, RANDOM_CONTENT);
    assert_eq!(reminder.content_bg, RANDOM_CONTENT);
    assert_eq!(reminder.gap_unit, Some(DurationUnit::Min));

    let mut fixed = sample(ReminderKind::Lock);
    fixed.mode = ReminderMode::Fixed;
    normalize(&mut fixed);
    assert!(fixed.from.is_empty());
    assert!(fixed.to.is_empty());
}

#[test]
fn validate_catches_each_boundary() {
    let reminder = sample(ReminderKind::Lock);
    validate(&reminder).unwrap();

    let mut bad = reminder.clone();
    bad.gap = MIN_GAP_MINUTES - 1;
    assert_eq!(validate(&bad).unwrap_err().code, "gap-out-of-range");

    bad = reminder.clone();
    bad.advance = MAX_ADVANCE_SEC + 1;
    assert_eq!(validate(&bad).unwrap_err().code, "advance-out-of-range");

    bad = reminder.clone();
    bad.popup_hold = 25;
    assert_eq!(validate(&bad).unwrap_err().code, "invalid-popup-hold");

    bad = reminder.clone();
    bad.title = "字".repeat(MAX_TITLE_CHARS + 1);
    assert_eq!(validate(&bad).unwrap_err().code, "title-too-long");

    bad = reminder.clone();
    bad.from = "9:00".into();
    assert_eq!(validate(&bad).unwrap_err().code, "invalid-time");

    bad = reminder.clone();
    bad.gap_unit = Some(DurationUnit::Hour);
    bad.gap = 30;
    assert_eq!(validate(&bad).unwrap_err().code, "unit-mismatch");
}

#[test]
fn find_and_find_mut_locate_by_id() {
    let mut list = vec![
        sample(ReminderKind::Lock),
        create("r2".to_string(), ReminderKind::Popup),
    ];
    assert_eq!(find(&list, "r2").unwrap().kind, ReminderKind::Popup);
    assert!(find(&list, "nope").is_none());
    find_mut(&mut list, "r1").unwrap().name = "改名".into();
    assert_eq!(list[0].name, "改名");
}
