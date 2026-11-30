//! 需求 07 中尚未被现有测试覆盖的页面规则：弹窗卡字段与五个落点、预提醒页字段、
//! 「不自动收起」、弹窗卡上的视频缩略条。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Library, PopupPosition, PreviewRequest, Reminder, ReminderKind, SessionForm,
    SessionKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::scheduler::FirePlan;
use jianjie_desktop_assistant_lib::domain::session::Session;

/// 基准固件，由 `tools/dump-seed.ts` 从 `createSeedState()` 导出。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 固定起点：2026-11-25 12:00:00 的毫秒时间戳。
const NOW: i64 = 1_795_588_800_000;

/// 读入固件并取出已生效设置、全部提醒与内容库。
fn seed() -> (AppConfig, Vec<Reminder>, Library) {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    (data.config_applied, data.reminders_saved, data.library)
}

/// 按 id 取一条提醒。
fn reminder(reminders: &[Reminder], id: &str) -> Reminder {
    reminders
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("基准固件里缺少提醒 {id}"))
        .clone()
}

/// R07-01：弹窗卡片按五个落点摆放，页面层本身不再区分位置。
#[test]
fn rule_r07_01_popup_card_five_positions() {
    let (mut config, reminders, library) = seed();
    let r2 = reminder(&reminders, "r2");
    let positions = [
        PopupPosition::BottomRight,
        PopupPosition::BottomLeft,
        PopupPosition::TopRight,
        PopupPosition::TopLeft,
        PopupPosition::Center,
    ];
    let mut labels = Vec::new();
    for position in positions {
        config.position = position;
        let mut session = Session::default();
        let mut last_bg = None;
        session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);
        let card = session.view(false).card.expect("弹窗会话应带卡片");
        assert_eq!(card.position, position, "卡片落点应跟设置一致");
        labels.push(card.position_label);
    }
    labels.sort();
    labels.dedup();
    assert_eq!(labels.len(), 5, "五个落点的显示名应互不相同");
}

/// R07-02：弹窗卡显示分类说明、标题、正文、时间、收起提示与稍后选项。
#[test]
fn rule_r07_09_popup_card_fields() {
    let (config, reminders, library) = seed();
    let r2 = reminder(&reminders, "r2");
    let mut session = Session::default();
    let mut last_bg = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);
    let card = session.view(false).card.expect("弹窗会话应带卡片");

    assert_eq!(
        card.kicker, "间隔提醒 · 每 45 分钟（09:30–18:00）",
        "分类说明取提醒的节奏文案"
    );
    assert_eq!(card.kind, ReminderKind::Popup, "弹窗卡类型是弹窗提醒");
    assert_eq!(card.title, r2.title, "标题取提醒标题（固件为「喝口水吧」）");
    assert_eq!(card.title, "喝口水吧");
    assert_eq!(card.text, r2.body, "正文取提醒正文");
    assert!(!card.text.is_empty(), "正文不应为空");
    assert_eq!(card.countdown_sec, 30, "r2 的弹出时长是 30 秒");
    assert_eq!(card.hold_sec, 30, "收起提示按 30 秒显示");
    assert_eq!(card.snooze, vec![1, 3, 5, 10, 15], "稍后选项取默认五档");
    assert_eq!(card.position_label, "桌面右下角", "默认落点右下角");
}

/// R07-04：预提醒页显示锁屏前的一整套内容与五个稍后选项。
#[test]
fn rule_r07_04_prelock_page_fields() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let request = PreviewRequest {
        kind: SessionKind::Prelock,
        form: Some(SessionForm::Fullscreen),
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    let mut session = Session::default();
    session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预提醒预览应能打开");
    let card = session.view(false).card.expect("预提醒页应带卡片");

    assert_eq!(card.kicker, "锁屏预提醒", "预提醒页的分类说明固定");
    assert_eq!(card.title, r1.title, "标题取提醒标题");
    assert_eq!(card.title, "该起来活动一下了");
    assert!(
        card.text.contains("5 分钟"),
        "预提醒信息应含「还有 5 分钟」的渲染结果，实际为 {}",
        card.text
    );
    assert!(!card.text.contains("{remaining}"), "占位符应已替换");
    assert_eq!(card.countdown_sec, 300, "大倒计时为 05:00");
    assert_eq!(card.snooze, vec![1, 3, 5, 10, 15], "五个稍后选项逐档显示");
}

/// R07-03 / B-02：选「不自动收起」后页面一直留着，直到用户点「知道了」。
#[test]
fn rule_r07_03_no_auto_close_waits_for_user() {
    let (config, reminders, library) = seed();
    let mut r2 = reminder(&reminders, "r2");
    r2.popup_hold = 0;
    let mut session = Session::default();
    let mut last_bg = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);

    let effects = session.tick(&config, &reminders, &library, NOW + 300_000);
    assert!(effects.is_empty(), "不自动收起时五分钟后也没有副作用");
    assert_eq!(
        session.view(false).kind,
        SessionKind::Popup,
        "五分钟后页面仍开着"
    );
    assert_eq!(
        session.view(false).card.expect("卡片仍在").countdown_sec,
        0,
        "收起提示显示「不自动收起」"
    );

    let effects = session.dismiss();
    assert_eq!(
        session.view(false).kind,
        SessionKind::None,
        "点「知道了」才关闭"
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, jianjie_desktop_assistant_lib::domain::session::SessionEffect::CloseCard { label } if label == "popup")),
        "关闭时应发出关窗副作用，实际为 {effects:?}"
    );
}

/// R07-14：弹窗提醒卡显示视频缩略条，点开的视频弹窗用内容库标题与时长。
#[test]
fn rule_r07_14_popup_card_video_thumbs() {
    let (config, reminders, library) = seed();
    let r2 = reminder(&reminders, "r2");
    assert!(r2.show_video, "r2 的固件配置允许显示视频");
    let v1 = library
        .items
        .iter()
        .find(|item| item.id == "v1")
        .expect("固件里应有视频 v1")
        .clone();

    let mut session = Session::default();
    let mut last_bg = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);
    let card = session.view(false).card.expect("弹窗会话应带卡片");
    assert!(
        card.videos.iter().any(|item| item.id == "v1"),
        "弹窗卡应列出可用的视频缩略条（含 v1），实际为 {:?}",
        card.videos
            .iter()
            .map(|item| item.id.clone())
            .collect::<Vec<_>>()
    );

    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: Some("v1".to_string()),
    };
    let mut player = Session::default();
    player
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("视频弹窗应能打开");
    let lock = player.view(false).lock.expect("应带锁屏数据");
    assert_eq!(lock.media_title, v1.title, "视频弹窗标题取内容库标题");
    assert_eq!(lock.video_duration, v1.duration, "视频弹窗时长取内容库时长");
    assert_eq!(lock.video_duration, 11, "v1 的固件时长是 11 秒");
}
