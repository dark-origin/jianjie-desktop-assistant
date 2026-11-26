//! R06-15 内容挑选规则的集成测试。
//!
//! 用固件里的提醒、已生效设置与内容库做输入，只改被测字段，锁定
//! `pick_content()` 在指定视频、关闭视频、不显示视频、随机回落与背景挑选上的行为。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Library, LockMode, Reminder, SharedData,
};
use jianjie_desktop_assistant_lib::domain::pick::pick_content;

/// 固件由 `tools/dump-seed.ts` 从 `createSeedState()` 导出，入库后不再改动。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 取固件里的第一条提醒（r1：锁屏型，随机视频、随机背景）。
fn reminder() -> Reminder {
    let data: SharedData = serde_json::from_str(SEED_FIXTURE).expect("固件应能反序列化");
    data.reminders_saved
        .into_iter()
        .find(|item| item.id == "r1")
        .expect("固件里应有 r1")
}

/// 取固件里已生效的设置。
fn config() -> AppConfig {
    let data: SharedData = serde_json::from_str(SEED_FIXTURE).expect("固件应能反序列化");
    data.config_applied
}

/// 取固件里的内容库（视频 v1–v5、背景图 b1–b5）。
fn library() -> Library {
    let data: SharedData = serde_json::from_str(SEED_FIXTURE).expect("固件应能反序列化");
    data.library
}

/// 规则 R06-15：提醒指定视频 id 且允许视频时，直接取该 id，并以视频形态播放。
#[test]
fn rule_r06_15_specified_video_is_used() {
    let mut reminder = reminder();
    reminder.show_video = true;
    reminder.content_video = "v2".into();

    let (picked, _) = pick_content(&reminder, &config(), &library(), None);

    assert_eq!(
        picked.mode,
        LockMode::Video,
        "指定了视频 id 时应以视频形态播放"
    );
    assert_eq!(
        picked.video.as_ref().map(|item| item.id.as_str()),
        Some("v2"),
        "应选中提醒指定的视频 v2"
    );
}

/// 规则 R06-15：关闭「显示视频」后不选视频，退回背景图形态且仍选到一张背景。
#[test]
fn rule_r06_15_show_video_off_falls_back_to_image() {
    let mut reminder = reminder();
    reminder.show_video = false;
    reminder.content_video = "v2".into();

    let (picked, _) = pick_content(&reminder, &config(), &library(), None);

    assert_eq!(
        picked.mode,
        LockMode::Image,
        "关闭显示视频后应以背景图形态展示"
    );
    assert!(
        picked.video.is_none(),
        "关闭显示视频后不应选中任何视频"
    );
    assert!(
        picked.bg.is_some(),
        "关闭显示视频后仍应选到一张背景图"
    );
}

/// 规则 R06-15：`content_video` 为 `none` 时不选视频，退回背景图形态且仍选到一张背景。
#[test]
fn rule_r06_15_no_video_content_falls_back_to_image() {
    let mut reminder = reminder();
    reminder.show_video = true;
    reminder.content_video = "none".into();

    let (picked, _) = pick_content(&reminder, &config(), &library(), None);

    assert_eq!(
        picked.mode,
        LockMode::Image,
        "指定 none 时不应以视频形态播放"
    );
    assert!(
        picked.video.is_none(),
        "指定 none 时不应选中任何视频"
    );
    assert!(picked.bg.is_some(), "指定 none 时仍应选到一张背景图");
}

/// 规则 R06-15：`content_video` 为 `random` 时回落到设置里的默认锁屏视频。
#[test]
fn rule_r06_15_random_video_falls_back_to_default() {
    let mut reminder = reminder();
    reminder.show_video = true;
    reminder.content_video = "random".into();
    let mut config = config();
    config.video_id = "v1".into();

    let (picked, _) = pick_content(&reminder, &config, &library(), None);

    assert_eq!(
        picked.mode,
        LockMode::Video,
        "回落到默认视频时应以视频形态播放"
    );
    assert_eq!(
        picked.video.as_ref().map(|item| item.id.as_str()),
        Some("v1"),
        "random 应回落到设置里的默认锁屏视频 v1"
    );
}

/// 规则 R06-15：指定背景图 id 时直接用该背景，不做随机挑选。
#[test]
fn rule_r06_15_specified_background_is_used() {
    let mut reminder = reminder();
    reminder.content_bg = "b3".into();

    let (picked, next_last) = pick_content(&reminder, &config(), &library(), Some("b1"));

    assert_eq!(
        picked.bg.as_ref().map(|item| item.id.as_str()),
        Some("b3"),
        "应选中提醒指定的背景图 b3"
    );
    assert_eq!(
        next_last.as_deref(),
        Some("b1"),
        "指定背景时没有随机挑选，应原样保留上次随机背景"
    );
}

/// 规则 R06-15：背景为 `random` 时避开上一次随机结果，且返回值记下本次挑中的 id。
#[test]
fn rule_r06_15_random_background_avoids_last_pick() {
    let mut reminder = reminder();
    reminder.content_bg = "random".into();
    let config = config();
    let library = library();

    let (first, last_bg) = pick_content(&reminder, &config, &library, None);
    let first_id = first
        .bg
        .as_ref()
        .map(|item| item.id.clone())
        .expect("候选非空时应选到一张随机背景");
    assert_eq!(
        last_bg.as_deref(),
        Some(first_id.as_str()),
        "随机挑选后应把本次背景 id 作为下次的避开依据返回"
    );

    let (second, second_last) = pick_content(&reminder, &config, &library, last_bg.as_deref());
    let second_id = second
        .bg
        .as_ref()
        .map(|item| item.id.as_str())
        .expect("候选非空时应选到一张随机背景");
    assert_ne!(
        second_id, first_id,
        "第二次随机背景应与第一次不同，避免连续重复"
    );
    assert_eq!(
        second_last.as_deref(),
        Some(second_id),
        "第二次返回值应等于第二次选中的背景 id"
    );
}
