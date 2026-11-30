//! 06 调度规则的集成测试（R06-01 至 R06-16）。
//!
//! 全部用例使用前端导出的基准固件，时间由 `chrono` 构造后直接传给调度器，
//! 不读系统时钟。每条用例对应需求文档 06 的一条规则，断言只覆盖可观察的
//! 下次触发表、事件列表与调度视图。

use chrono::{Local, TimeZone};
use jianjie_desktop_assistant_lib::domain::model::{AppConfig, PauseSource, Reminder, SharedData};
use jianjie_desktop_assistant_lib::domain::scheduler::{
    FirePlan, MISS_SKIP_MS, PAUSE_CHECK_MS, Scheduler, SchedulerEvent,
};

/// 固件由 `tools/dump-seed.ts` 从 `createSeedState()` 导出，入库后不再改动。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 测试基准日期：2026-11-25（周三，无夏令时）。
fn at(hour: u32, minute: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 25, hour, minute, 0)
        .single()
        .expect("测试日期应能构造本地时刻")
        .timestamp_millis()
}

/// 反序列化固件，得到六个共享域的基准数据。
fn seed() -> SharedData {
    serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据")
}

/// 按 id 取一条提醒的副本，便于改写字段而不污染固件。
fn reminder(data: &SharedData, id: &str) -> Reminder {
    data.reminders_saved
        .iter()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("基准固件里应有提醒 {id}"))
        .clone()
}

/// 只在暂停时段内生效的设置：时段 12:00–13:30。
fn config_in_window(data: &SharedData) -> AppConfig {
    let mut config = data.config_applied.clone();
    config.pause_window = true;
    config
}

/// R06-01：间隔型提醒按「上次触发 + 间隔」算出下次触发，首次重排以上次触发记为当下。
#[test]
fn rule_r06_01_interval_reschedule_adds_gap() {
    let data = seed();
    let now = at(11, 0);
    let r2 = reminder(&data, "r2");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r2), now);

    assert_eq!(
        scheduler.next_fire().get("r2").copied(),
        Some(now + 45 * 60_000),
        "间隔 45 分钟的提醒应在 11:45 触发"
    );
    assert_eq!(
        scheduler.last_fired("r2"),
        Some(now),
        "首次重排应把上次触发记为当下，避免补发历史间隔"
    );
}

/// R06-02：定时型提醒的下次触发等于时间点减去提前量。
#[test]
fn rule_r06_02_fixed_reschedule_subtracts_advance() {
    let data = seed();
    let now = at(11, 0);
    let r1 = reminder(&data, "r1");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r1), now);

    assert_eq!(
        scheduler.next_fire().get("r1").copied(),
        Some(at(12, 25)),
        "12:30 的锁屏提醒提前 300 秒，应在 12:25 弹出预提醒"
    );
}

/// R06-03：停用的提醒不参与排期，也不会到点触发。
#[test]
fn rule_r06_03_disabled_reminder_not_scheduled() {
    let data = seed();
    let now = at(11, 0);
    let mut r1 = reminder(&data, "r1");
    r1.enabled = false;
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, now);
    assert!(
        scheduler.next_fire().get("r1").is_none(),
        "停用的提醒不应出现在下次触发表里"
    );

    let events = scheduler.tick(&reminders, at(12, 25), false);
    assert!(
        events.is_empty(),
        "停用的提醒到点也不应产生任何事件，实际 {events:?}"
    );
}

/// R06-04：锁屏型提醒提前量大于零时，先弹预提醒卡。
#[test]
fn rule_r06_04_lock_with_advance_fires_prelock() {
    let data = seed();
    let now = at(11, 0);
    let r1 = reminder(&data, "r1");
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, now);

    let fire_at = scheduler.next_fire()["r1"];
    let events = scheduler.tick(&reminders, fire_at, false);

    assert_eq!(
        events,
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Prelock,
        }],
        "提前 300 秒的锁屏提醒应走预提醒路径"
    );
}

/// R06-05：锁屏型提醒提前量为零时，直接进入健康锁屏。
#[test]
fn rule_r06_05_lock_without_advance_fires_lock() {
    let data = seed();
    let now = at(11, 0);
    let mut r1 = reminder(&data, "r1");
    r1.advance = 0;
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, now);

    assert_eq!(
        scheduler.next_fire().get("r1").copied(),
        Some(at(12, 30)),
        "提前量为零时下次触发就是规则时间本身"
    );
    let events = scheduler.tick(&reminders, at(12, 30), false);

    assert_eq!(
        events,
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Lock,
        }],
        "提前量为零的锁屏提醒应直接进锁屏"
    );
}

/// R06-06：弹窗型提醒到点走弹窗卡路径。
#[test]
fn rule_r06_06_popup_reminder_fires_popup_plan() {
    let data = seed();
    let now = at(11, 0);
    let r2 = reminder(&data, "r2");
    let reminders = vec![r2];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, now);

    let fire_at = scheduler.next_fire()["r2"];
    let events = scheduler.tick(&reminders, fire_at, false);

    assert_eq!(
        events,
        vec![SchedulerEvent::Fire {
            reminder_id: "r2".to_string(),
            plan: FirePlan::Popup,
        }],
        "弹窗型提醒应走角落卡路径"
    );
}

/// R06-07：暂停中不触发提醒；手动暂停与时段暂停都进入暂停态。
#[test]
fn rule_r06_07_pause_holds_scheduler() {
    let data = seed();
    let config = data.config_applied.clone();
    let now = at(11, 0);

    let mut scheduler = Scheduler::default();
    assert!(
        scheduler.pause(PauseSource::Manual, &config),
        "应能进入手动暂停"
    );
    assert!(scheduler.is_paused(), "手动暂停后应处于暂停态");
    assert!(
        scheduler.view(&config, now).paused,
        "调度视图应把暂停态暴露给前端"
    );
    assert_eq!(
        scheduler.view(&config, now).pause_status_text,
        "已暂停",
        "手动暂停的状态文字应为「已暂停」"
    );

    let window_config = config_in_window(&data);
    let mut window_scheduler = Scheduler::default();
    window_scheduler.check_pause_window(&window_config, at(12, 30));
    assert!(
        window_scheduler.is_paused(),
        "进入暂停时段后同样应处于暂停态"
    );
}

/// R06-08：进入暂停时段自动暂停，离开时段自动恢复；检查间隔为 20 秒。
#[test]
fn rule_r06_08_pause_window_enter_and_leave() {
    let data = seed();
    let config = config_in_window(&data);

    let mut scheduler = Scheduler::default();
    assert_eq!(
        scheduler.check_pause_window(&config, at(12, 30)),
        vec![SchedulerEvent::WindowPauseStarted {
            pause_to: "13:30".to_string(),
        }],
        "12:30 落在 12:00–13:30 内，应产生进入时段事件"
    );
    assert!(scheduler.is_paused(), "进入时段后应暂停");

    assert_eq!(
        scheduler.check_pause_window(&config, at(14, 0)),
        vec![SchedulerEvent::WindowPauseEnded],
        "14:00 已离开时段，应产生离开时段事件"
    );
    assert!(!scheduler.is_paused(), "离开时段后应自动恢复");

    assert_eq!(PAUSE_CHECK_MS, 20_000, "暂停时段的检查间隔应为 20 秒");
}

/// R06-10：手动暂停优先，时段外检查不会解除手动暂停。
#[test]
fn rule_r06_10_manual_pause_survives_window_check() {
    let data = seed();
    let config = config_in_window(&data);
    let now = at(14, 0);

    let mut scheduler = Scheduler::default();
    scheduler.pause(PauseSource::Manual, &config);

    let events = scheduler.check_pause_window(&config, now);

    assert!(
        events.is_empty(),
        "手动暂停期间不应产生任何时段事件，实际 {events:?}"
    );
    assert!(scheduler.is_paused(), "手动暂停不应被时段检查解除");
    assert_eq!(
        scheduler.reason(),
        Some(PauseSource::Manual),
        "暂停来源应仍是手动"
    );
}

/// R06-11：时段内手动恢复后，本时段不再自动暂停，状态文字回到「运行中」。
#[test]
fn rule_r06_11_resume_inside_window_suppresses_repause() {
    let data = seed();
    let config = config_in_window(&data);
    let now = at(12, 30);

    let mut scheduler = Scheduler::default();
    scheduler.pause(PauseSource::Window, &config);
    scheduler.resume_by_user(&config, now);

    assert!(!scheduler.is_paused(), "手动恢复后应解除暂停");
    assert!(
        scheduler.window_suppressed(&config),
        "时段内手动恢复应记下本时段不再自动暂停"
    );

    let events = scheduler.check_pause_window(&config, now);
    assert!(
        events.is_empty(),
        "本时段已手动恢复，检查不应再次暂停，实际 {events:?}"
    );
    assert!(!scheduler.is_paused(), "检查后仍应保持恢复状态");

    let view = scheduler.view(&config, now);
    assert_eq!(view.pause_status_text, "运行中", "状态文字应为「运行中」");
}

/// R06-13：稍后 N 分钟把下次触发改成现在加 N 分钟。
#[test]
fn rule_r06_13_snooze_shifts_next_fire() {
    let data = seed();
    let now = at(11, 0);
    let r1 = reminder(&data, "r1");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r1), now);
    scheduler.snooze("r1", 5, now);

    assert_eq!(
        scheduler.next_fire()["r1"],
        now + 5 * 60_000,
        "稍后 5 分钟应把下次触发推到 11:05"
    );
}

/// R06-14：保存后重算；休息时长不参与触发计算，时间点改动立即生效。
#[test]
fn rule_r06_14_resave_reschedules_fixed_times() {
    let data = seed();
    let now = at(11, 0);
    let r1 = reminder(&data, "r1");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r1), now);
    let before = scheduler.next_fire()["r1"];

    let mut config = data.config_applied.clone();
    config.duration = 45;
    scheduler.reschedule_all(std::slice::from_ref(&r1), now);
    assert_eq!(
        scheduler.next_fire()["r1"],
        before,
        "休息时长不参与触发计算，改动后下次触发不应变化"
    );

    let mut moved = r1.clone();
    moved.times = vec!["14:15".to_string()];
    scheduler.reschedule_all(std::slice::from_ref(&moved), now);
    assert_eq!(
        scheduler.next_fire()["r1"],
        at(14, 10),
        "时间点改成 14:15 后，提前 300 秒应在 14:10 触发"
    );
}

/// R06-16：重启后按当下重算，不补发过去的间隔。
#[test]
fn rule_r06_16_restart_recomputes_without_catch_up() {
    let data = seed();
    let now = at(11, 0);
    let r2 = reminder(&data, "r2");
    let reminders = vec![r2];

    let mut restarted = Scheduler::default();
    restarted.reschedule_all(&reminders, now);

    assert_eq!(
        restarted.next_fire()["r2"],
        now + 45 * 60_000,
        "重启后间隔型提醒应从当下再加一个间隔"
    );

    let events = restarted.tick(&reminders, now, false);
    assert!(
        events.is_empty(),
        "重启当下不应补发过去的提醒，实际 {events:?}"
    );
}

/// 过期超过 60 秒的提醒记为错过并跳过，不再弹窗。
#[test]
fn rule_r06_09_missed_reminder_is_skipped() {
    let data = seed();
    let now = at(11, 0);
    let mut r2 = reminder(&data, "r2");
    r2.gap = 1;
    let reminders = vec![r2];

    let mut scheduler = Scheduler::default();
    // 三分钟前排期，间隔 1 分钟，因此下次触发是两分钟前，已超出错过阈值。
    scheduler.reschedule_all(&reminders, now - 3 * MISS_SKIP_MS);

    let events = scheduler.tick(&reminders, now, false);

    assert_eq!(
        events,
        vec![SchedulerEvent::Missed {
            reminder_id: "r2".to_string(),
        }],
        "过期超过 60 秒应记为错过而不是触发"
    );
    assert_eq!(
        scheduler.next_fire()["r2"],
        now + 60_000,
        "错过之后应从当下重排一个间隔，而不是停在过去的时刻"
    );
    let follow_up = scheduler.tick(&reminders, now + 1000, false);
    assert!(
        !follow_up
            .iter()
            .any(|event| matches!(event, SchedulerEvent::Missed { .. })),
        "重排后不应再连续记错过，实际 {follow_up:?}"
    );

    assert_eq!(MISS_SKIP_MS, 60_000, "错过阈值应为 60 秒");
}

/// 刚好过期 60 秒仍算有效，正常触发。
#[test]
fn rule_r06_09_missed_threshold_boundary_fires() {
    let data = seed();
    let now = at(11, 0);
    let mut r2 = reminder(&data, "r2");
    r2.gap = 1;
    let reminders = vec![r2];

    let mut scheduler = Scheduler::default();
    // 刚好两分钟前排期、间隔 1 分钟，因此下次触发正好是 60 秒前。
    scheduler.reschedule_all(&reminders, now - 2 * MISS_SKIP_MS);

    let events = scheduler.tick(&reminders, now, false);

    assert_eq!(
        events,
        vec![SchedulerEvent::Fire {
            reminder_id: "r2".to_string(),
            plan: FirePlan::Popup,
        }],
        "过期恰好 60 秒仍在阈值内，应正常触发"
    );
}

/// 间隔改动立即重排：改短立刻到期，改长从当下重算。
#[test]
fn rule_r06_09_gap_change_reschedules_immediately() {
    let data = seed();
    let now = at(11, 0);
    let r2 = reminder(&data, "r2");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r2), now);
    assert_eq!(
        scheduler.next_fire()["r2"],
        now + 45 * 60_000,
        "初始间隔 45 分钟应在 11:45 触发"
    );

    let mut shorter = r2.clone();
    shorter.gap = 20;
    // 卡片开着时 tick 只重排不触发，可以单独观察「立刻到期」的时间表。
    let events = scheduler.tick(std::slice::from_ref(&shorter), now, true);
    assert_eq!(
        events,
        vec![SchedulerEvent::Rescheduled],
        "改短间隔只应产生重排事件，实际 {events:?}"
    );
    assert_eq!(
        scheduler.next_fire()["r2"],
        now,
        "间隔改短后下次触发应立刻到期"
    );

    let mut longer = r2.clone();
    longer.gap = 90;
    let events = scheduler.tick(std::slice::from_ref(&longer), now, false);
    assert_eq!(
        events,
        vec![SchedulerEvent::Rescheduled],
        "改长间隔只应重排，不应立即触发，实际 {events:?}"
    );
    assert_eq!(
        scheduler.next_fire()["r2"],
        now + 90 * 60_000,
        "间隔改长后应从当下重算一个完整间隔"
    );
}

/// R06-12：角落卡开着时，其它提醒到点等待，且不改动它们的时间表。
#[test]
fn rule_r06_12_card_open_waits_for_next_tick() {
    let data = seed();
    let now = at(11, 0);
    let r1 = reminder(&data, "r1");
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, now);
    let fire_at = scheduler.next_fire()["r1"];

    let events = scheduler.tick(&reminders, fire_at, true);
    assert!(
        events.is_empty(),
        "角落卡开着时不应触发新的提醒，实际 {events:?}"
    );
    assert_eq!(
        scheduler.next_fire()["r1"],
        fire_at,
        "等待期间不应改动下次触发时间"
    );

    let events = scheduler.tick(&reminders, fire_at, false);
    assert_eq!(
        events,
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Prelock,
        }],
        "卡片关掉后同一时刻应正常触发"
    );
}

/// 带秒的本地时刻，用于「同一分钟内不重复触发」与 1 秒提前量的边界。
fn at_sec(hour: u32, minute: u32, second: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 25, hour, minute, second)
        .single()
        .expect("测试日期应能构造本地时刻")
        .timestamp_millis()
}

/// 次日同一时刻。
fn next_day(hour: u32, minute: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 26, hour, minute, 0)
        .single()
        .expect("测试日期应能构造本地时刻")
        .timestamp_millis()
}

/// R06-02：定时提醒的每组时间各触发一次，互不影响。
#[test]
fn rule_r06_02_fixed_times_each_fire_once() {
    let data = seed();
    let mut r1 = reminder(&data, "r1");
    r1.advance = 0;
    r1.times = vec!["09:00".to_string(), "15:00".to_string()];
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, at(8, 0));
    assert_eq!(
        scheduler.next_fire()["r1"],
        at(9, 0),
        "第一个时间点 09:00 应先触发"
    );
    assert_eq!(
        scheduler.tick(&reminders, at(9, 0), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Lock,
        }],
        "09:00 应触发一次"
    );
    assert_eq!(
        scheduler.next_fire()["r1"],
        at(15, 0),
        "触发后应排到同一组的 15:00，而不是次日 09:00"
    );
    assert!(
        scheduler.tick(&reminders, at(12, 0), false).is_empty(),
        "两组时间之间不应触发"
    );
    assert_eq!(
        scheduler.tick(&reminders, at(15, 0), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Lock,
        }],
        "15:00 应再触发一次"
    );
    assert!(
        scheduler.tick(&reminders, at(16, 0), false).is_empty(),
        "当天两组时间都触发后不应补发"
    );
}

/// R06-02 / B-03：定时提醒只在自己的那一分钟触发一次。
#[test]
fn rule_r06_09_fixed_fires_once_per_minute() {
    let data = seed();
    let mut r1 = reminder(&data, "r1");
    r1.advance = 0;
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, at(12, 0));

    assert!(
        scheduler
            .tick(&reminders, at_sec(12, 29, 59), false)
            .is_empty(),
        "12:29:59 还没到点"
    );
    assert_eq!(
        scheduler.tick(&reminders, at(12, 30), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Lock,
        }],
        "12:30:00 应触发一次"
    );
    assert_eq!(
        scheduler.next_fire()["r1"],
        next_day(12, 30),
        "当天只剩这一次，触发后应排到次日 12:30"
    );
    assert!(
        scheduler
            .tick(&reminders, at_sec(12, 30, 30), false)
            .is_empty(),
        "同一分钟内不应重复触发"
    );
    assert!(
        scheduler.tick(&reminders, at(12, 31), false).is_empty(),
        "过点之后不应补发"
    );
}

/// R06-04 / B-04：提前 1 秒时在 12:29:59 弹预提醒，倒计时由会话接管进锁屏。
#[test]
fn rule_r06_04_one_second_advance_routes_prelock() {
    let data = seed();
    let mut r1 = reminder(&data, "r1");
    r1.advance = 1;
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, at(12, 0));
    assert_eq!(
        scheduler.next_fire()["r1"],
        at_sec(12, 29, 59),
        "提前 1 秒应在 12:29:59 触发"
    );
    assert_eq!(
        scheduler.tick(&reminders, at_sec(12, 29, 59), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Prelock,
        }],
        "提前量为正应走预提醒路径"
    );
    assert!(
        scheduler.tick(&reminders, at(12, 30), false).is_empty(),
        "进锁屏由预提醒倒计时接管，调度器不再重复触发"
    );
}

/// R06-09 / U-11：全屏暂停只占一层，退出全屏只解这一层。
#[test]
fn rule_r06_09_stage_pause_layer_only() {
    let data = seed();
    let config = data.config_applied.clone();

    let mut scheduler = Scheduler::default();
    assert!(scheduler.pause(PauseSource::Stage, &config));
    assert!(scheduler.resume(Some(PauseSource::Stage)));
    assert!(
        !scheduler.is_paused(),
        "只暂停全屏一层时，退出全屏应回到运行中"
    );

    assert!(scheduler.pause(PauseSource::Manual, &config));
    assert!(
        !scheduler.pause(PauseSource::Stage, &config),
        "已经手动暂停时全屏不应占用第二层"
    );
    assert!(
        !scheduler.resume(Some(PauseSource::Stage)),
        "退出全屏不能解掉手动暂停"
    );
    assert_eq!(
        scheduler.reason(),
        Some(PauseSource::Manual),
        "退出全屏后原因只剩手动"
    );
    assert!(
        scheduler.resume(Some(PauseSource::Manual)),
        "手动恢复才解除暂停"
    );
}

/// R06-08 / U-10：暂停时段支持跨夜，进出时段各发一次事件。
#[test]
fn rule_r06_08_cross_midnight_window() {
    let data = seed();
    let mut config = data.config_applied.clone();
    config.pause_window = true;
    config.pause_from = "22:00".into();
    config.pause_to = "08:00".into();

    assert!(
        Scheduler::in_pause_window(&config, at(23, 0)),
        "23:00 在跨夜时段内"
    );
    assert!(
        Scheduler::in_pause_window(&config, at(0, 0)),
        "00:00 在跨夜时段内"
    );
    assert!(
        Scheduler::in_pause_window(&config, at(7, 59)),
        "07:59 在跨夜时段内"
    );
    assert!(
        !Scheduler::in_pause_window(&config, at(8, 0)),
        "08:00 已离开时段"
    );
    assert!(
        !Scheduler::in_pause_window(&config, at(12, 0)),
        "12:00 不在时段内"
    );

    let mut scheduler = Scheduler::default();
    assert_eq!(
        scheduler.check_pause_window(&config, at(22, 0)),
        vec![SchedulerEvent::WindowPauseStarted {
            pause_to: "08:00".to_string(),
        }],
        "22:00 应自动暂停"
    );
    assert_eq!(
        scheduler.check_pause_window(&config, at(8, 0)),
        vec![SchedulerEvent::WindowPauseEnded],
        "08:00 应自动恢复"
    );
}

/// R06-08 / B-05：起止时间相同视为没有时段，不暂停。
#[test]
fn rule_r06_09_start_equals_end_is_no_window() {
    let data = seed();
    let mut config = data.config_applied.clone();
    config.pause_window = true;
    config.pause_from = "12:00".into();
    config.pause_to = "12:00".into();

    assert!(!Scheduler::in_pause_window(&config, at(12, 0)));
    assert!(!Scheduler::in_pause_window(&config, at(23, 59)));
    let mut scheduler = Scheduler::default();
    assert!(scheduler.check_pause_window(&config, at(12, 0)).is_empty());
    assert!(!scheduler.is_paused(), "没有时段时不应暂停");
    assert_eq!(
        scheduler.view(&config, at(12, 0)).pause_status_text,
        "运行中",
        "状态文字应保持运行中"
    );
}

/// R06-10 / U-12：手动暂停优先进出时段都不改变它。
#[test]
fn rule_r06_10_manual_survives_window_enter_and_leave() {
    let data = seed();
    let config = config_in_window(&data);

    let mut scheduler = Scheduler::default();
    assert!(scheduler.pause(PauseSource::Manual, &config));

    assert!(
        scheduler.check_pause_window(&config, at(12, 0)).is_empty(),
        "进入时段不应产生事件"
    );
    assert!(
        scheduler.check_pause_window(&config, at(13, 30)).is_empty(),
        "离开时段也不应产生事件"
    );
    assert_eq!(
        scheduler.reason(),
        Some(PauseSource::Manual),
        "原因应始终是手动暂停"
    );
    scheduler.resume_by_user(&config, at(14, 0));
    assert!(!scheduler.is_paused(), "只有用户恢复才解除手动暂停");
}

/// R06-11 / U-13：时段内手动恢复后本时段不再自动暂停，次日重新生效。
#[test]
fn rule_r06_11_suppression_expires_next_day() {
    let data = seed();
    let config = config_in_window(&data);

    let mut scheduler = Scheduler::default();
    scheduler.check_pause_window(&config, at(12, 0));
    assert!(scheduler.is_paused(), "12:00 应自动暂停");
    scheduler.resume_by_user(&config, at(12, 10));
    assert!(!scheduler.is_paused(), "手动恢复后回到运行中");

    assert!(
        scheduler.check_pause_window(&config, at(12, 30)).is_empty(),
        "本时段内不再自动暂停"
    );
    assert!(
        scheduler.check_pause_window(&config, at(13, 31)).is_empty(),
        "离开时段也不产生事件"
    );
    assert!(!scheduler.is_paused(), "离开时段后仍运行中");

    assert_eq!(
        scheduler.check_pause_window(&config, next_day(12, 0)),
        vec![SchedulerEvent::WindowPauseStarted {
            pause_to: "13:30".to_string(),
        }],
        "次日 12:00 应重新按时段自动暂停"
    );
}

/// R06-13 / U-15：稍后到点重弹一次；比原计划晚的时间不会补发。
#[test]
fn rule_r06_13_snooze_refires_at_target() {
    let data = seed();
    let now = at(12, 25);
    let r1 = reminder(&data, "r1");
    let reminders = vec![r1];

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(&reminders, at(12, 0));
    scheduler.snooze("r1", 3, now);
    assert_eq!(
        scheduler.next_fire()["r1"],
        now + 3 * 60_000,
        "稍后 3 分钟应把下次触发改成 12:28"
    );
    assert!(
        scheduler.tick(&reminders, at(12, 27), false).is_empty(),
        "12:27 不应重弹"
    );
    assert_eq!(
        scheduler.tick(&reminders, at(12, 28), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r1".to_string(),
            plan: FirePlan::Prelock,
        }],
        "12:28 应重新打开预提醒"
    );
}

/// R06-13 / U-09：第二次稍后顶掉第一次的下次触发时间。
#[test]
fn rule_r06_13_snooze_replaces_previous_target() {
    let data = seed();
    let r1 = reminder(&data, "r1");

    let mut scheduler = Scheduler::default();
    scheduler.reschedule_all(std::slice::from_ref(&r1), at(12, 0));
    scheduler.snooze("r1", 3, at(12, 25));
    assert_eq!(scheduler.next_fire()["r1"], at(12, 28));
    scheduler.snooze("r1", 10, at(12, 28));
    assert_eq!(
        scheduler.next_fire()["r1"],
        at(12, 38),
        "第二次稍后应改成 12:38，前一个 12:28 被顶掉"
    );
}
