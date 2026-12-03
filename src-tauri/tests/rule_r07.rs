//! 需求 07 的提醒页规则集成测试：角落卡、倒计时、稍后、取消锁屏与整屏预览页。
//!
//! 用例只驱动 `domain::session::Session` 这个纯状态机，时间由测试传入固定时刻，
//! 因此每条规则都能在不启动窗口的前提下断言状态与副作用事件。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Id, Library, PopupPosition, PreviewRequest, Reminder, ReminderKind, SessionForm,
    SessionKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::scheduler::FirePlan;
use jianjie_desktop_assistant_lib::domain::session::{Session, SessionEffect};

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

/// 按 id 取一条提醒；缺失时直接失败，避免用例静默跑空。
fn reminder(reminders: &[Reminder], id: &str) -> Reminder {
    reminders
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("基准固件里缺少提醒 {id}"))
        .clone()
}

/// 在副作用列表里找一条 Toast 的标题；没有提示条时返回 `None`。
fn toast_title(effects: &[SessionEffect]) -> Option<&str> {
    effects.iter().find_map(|effect| match effect {
        SessionEffect::Toast { title, .. } => Some(title.as_str()),
        _ => None,
    })
}

/// 断言副作用列表里出现 `OpenCard`，形态与标签与期望一致。
fn assert_open_card(effects: &[SessionEffect], label: &str, form: SessionForm) {
    let found = effects.iter().any(|effect| match effect {
        SessionEffect::OpenCard {
            label: got_label,
            form: got_form,
            ..
        } => got_label == label && *got_form == form,
        _ => false,
    });
    assert!(
        found,
        "副作用里期望出现 OpenCard{{{label}, {form:?}}}，实际为 {effects:?}"
    );
}

/// R07-08：锁屏型提醒提前量大于零时，到点先弹预提醒页（整屏页，与预览同一套样式）。
#[test]
fn rule_r07_08_prelock_fire_opens_fullscreen_page() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;

    let effects =
        session.open_from_fire(FirePlan::Prelock, &r1, &config, &library, &mut last_bg, NOW);
    let view = session.view(false);

    assert_eq!(
        view.kind,
        SessionKind::Prelock,
        "预提醒到点应进入 prelock 会话"
    );
    assert_eq!(
        view.form,
        SessionForm::Fullscreen,
        "到点打开的预提醒页与预览同一套整屏样式"
    );
    assert!(view.card.is_some(), "角落卡会话必须带卡片数据");
    assert!(!view.preview, "到点打开的会话不是预览");
    assert_open_card(&effects, "prelock", SessionForm::Fullscreen);
}

/// R07-06：预提醒卡的文案、倒计时与落点显示名。
#[test]
fn rule_r07_06_prelock_card_copy_and_countdown() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    assert_eq!(
        config.position,
        PopupPosition::BottomRight,
        "固件里落点应为右下角"
    );
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;

    session.open_from_fire(FirePlan::Prelock, &r1, &config, &library, &mut last_bg, NOW);
    let card = session.view(false).card.expect("预提醒会话应带卡片");

    assert_eq!(
        card.countdown_sec, config.advance,
        "卡片倒计时应等于锁屏设置里的提前量秒数"
    );
    assert_eq!(card.countdown_sec, 300, "r1 的提前量是 300 秒");
    assert!(
        !card.text.contains("{remaining}"),
        "正文占位符应已替换，实际为 {}",
        card.text
    );
    assert!(
        card.text.contains("5 分钟"),
        "300 秒应格式化成「5 分钟」，实际为 {}",
        card.text
    );
    assert_eq!(card.kicker, "锁屏预提醒");
    assert_eq!(card.position_label, "桌面右下角");
}

/// R07-06：预提醒倒计时归零后关卡片、进正式锁屏。
#[test]
fn rule_r07_06_countdown_zero_enters_lock() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Prelock, &r1, &config, &library, &mut last_bg, NOW);

    let effects = session.tick(&config, &reminders, &library, NOW + 300_000);
    let view = session.view(false);

    assert!(
        effects.contains(&SessionEffect::CloseCard {
            label: "prelock".into()
        }),
        "倒计时归零应先关闭预提醒卡，实际为 {effects:?}"
    );
    assert!(
        effects.contains(&SessionEffect::OpenLock),
        "倒计时归零应打开健康锁屏，实际为 {effects:?}"
    );
    assert_eq!(view.kind, SessionKind::Lock, "应进入锁屏会话");
    assert!(!view.preview, "倒计时归零进入的是正式锁屏");
    let lock = view.lock.expect("锁屏会话应带锁屏数据");
    assert_eq!(lock.duration_sec, 20 * 60, "正式休息时长取设置里的 20 分钟");
}

/// R07-09：弹窗卡上的「稍后」关掉卡片并把提醒推到 N 分钟后。
#[test]
fn rule_r07_09_snooze_reschedules_and_closes() {
    let (config, reminders, library) = seed();
    let r2 = reminder(&reminders, "r2");
    assert_eq!(r2.kind, ReminderKind::Popup, "r2 应是弹窗型提醒");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);

    let effects = session.snooze(5);

    assert!(
        effects.contains(&SessionEffect::Snooze {
            reminder_id: "r2".to_string(),
            minutes: 5,
        }),
        "稍后应把 r2 推后 5 分钟，实际为 {effects:?}"
    );
    assert_eq!(
        toast_title(&effects),
        Some("已稍后 5 分钟"),
        "稍后应给出对应提示条"
    );
    assert_eq!(
        session.view(false).kind,
        SessionKind::None,
        "稍后应关闭当前卡片"
    );
}

/// R07-10：取消本次锁屏后按原规则重排提醒。
#[test]
fn rule_r07_10_cancel_lock_reschedules() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Prelock, &r1, &config, &library, &mut last_bg, NOW);

    let effects = session.cancel_lock();

    assert!(
        effects.contains(&SessionEffect::Reschedule {
            reminder_id: "r1".to_string(),
        }),
        "取消锁屏应重排 r1，实际为 {effects:?}"
    );
    assert_eq!(
        toast_title(&effects),
        Some("本次锁屏已取消"),
        "取消锁屏应给出对应提示条"
    );
    assert_eq!(
        session.view(false).kind,
        SessionKind::None,
        "取消后不应残留会话"
    );
}

/// R07-08：弹窗卡按停留时长自动收起。
#[test]
fn rule_r07_08_popup_card_auto_closes() {
    let (config, reminders, library) = seed();
    let mut r2 = reminder(&reminders, "r2");
    assert_eq!(reminders.len(), 5, "基准固件应有 5 条提醒");
    r2.popup_hold = 20;
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);

    let effects = session.tick(&config, &reminders, &library, NOW + 20_000);

    assert_eq!(
        toast_title(&effects),
        Some("弹窗提醒已收起"),
        "停留时长归零应给出收起提示，实际为 {effects:?}"
    );
    assert_eq!(
        session.view(false).kind,
        SessionKind::None,
        "自动收起后不应残留会话"
    );
}

/// R07-08：手动关闭弹窗卡。
#[test]
fn rule_r07_08_dismiss_closes_popup_card() {
    let (config, reminders, library) = seed();
    let r2 = reminder(&reminders, "r2");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);

    let effects = session.dismiss();

    assert_eq!(
        toast_title(&effects),
        Some("提示已关闭"),
        "手动关闭应给出提示条，实际为 {effects:?}"
    );
    assert_eq!(
        session.view(false).kind,
        SessionKind::None,
        "关闭后不应残留会话"
    );
    assert!(
        effects.contains(&SessionEffect::CloseCard {
            label: "popup".into()
        }),
        "关闭弹窗卡应发出对应的关窗副作用，实际为 {effects:?}"
    );
}

/// R07-08：整屏预览页以 fullscreen 形态打开锁屏预提醒。
#[test]
fn rule_r07_08_preview_prelock_opens_fullscreen() {
    let (config, reminders, library) = seed();
    let request = PreviewRequest {
        kind: SessionKind::Prelock,
        form: Some(SessionForm::Fullscreen),
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    let mut session = Session::default();

    let effects = session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览请求应成功");
    let view = session.view(false);

    assert_eq!(view.kind, SessionKind::Prelock);
    assert_eq!(
        view.form,
        SessionForm::Fullscreen,
        "整屏预览页应为 fullscreen"
    );
    assert!(view.preview, "open_preview 打开的会话是预览");
    assert_open_card(&effects, "prelock", SessionForm::Fullscreen);
    let card = view.card.expect("整屏预览页也应带卡片数据");
    let expected: Id = "r1".to_string();
    assert_eq!(card.reminder_id, expected, "预览应按 id 取到 r1");
}

/// 回归（H2）：换卡片前先关掉上一张，旧卡片窗口不能残留。
///
/// 到点开新卡片与预览顶掉已有卡片两条路径都要先发关窗副作用，否则旧窗口
/// 留在屏幕上，之后也没人再关它。
#[test]
fn regression_h2_new_card_closes_previous_card() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let r2 = reminder(&reminders, "r2");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;

    session.open_from_fire(FirePlan::Prelock, &r1, &config, &library, &mut last_bg, NOW);
    let effects =
        session.open_from_fire(FirePlan::Popup, &r2, &config, &library, &mut last_bg, NOW);

    assert!(
        effects.contains(&SessionEffect::CloseCard {
            label: "prelock".into()
        }),
        "到点换卡片应先关掉预提醒窗口，实际为 {effects:?}"
    );
    assert_open_card(&effects, "popup", SessionForm::Fullscreen);

    let request = PreviewRequest {
        kind: SessionKind::Prelock,
        form: Some(SessionForm::Fullscreen),
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    let effects = session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览请求应成功");

    assert!(
        effects.contains(&SessionEffect::CloseCard {
            label: "popup".into()
        }),
        "预览顶掉弹窗卡时应先关掉弹窗窗口，实际为 {effects:?}"
    );
    assert_open_card(&effects, "prelock", SessionForm::Fullscreen);
    assert_eq!(
        session.view(false).kind,
        SessionKind::Prelock,
        "最终只应留下新开的预提醒会话"
    );
}
