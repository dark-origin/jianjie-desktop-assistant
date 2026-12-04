//! 需求 03 中尚未被现有测试覆盖的纯规则：间隔单位换算边界与「只在生效时段内触发」。

use chrono::{Days, Local, TimeZone};
use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, DurationUnit, Reminder, ReminderKind, ReminderMode, SharedData,
};
use jianjie_desktop_assistant_lib::domain::reminder::{ReminderField, create, set_field};
use jianjie_desktop_assistant_lib::domain::scheduler::{FirePlan, Scheduler, SchedulerEvent};

/// 基准固件，由 `tools/dump-seed.ts` 从 `createSeedState()` 导出。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 固件里的已生效设置，供调度器读取全局预提醒提前量。
fn config() -> AppConfig {
    serde_json::from_str::<SharedData>(SEED_FIXTURE)
        .expect("基准固件应能反序列化")
        .config_applied
}

/// 2026-11-25 的某个本地时刻。
fn at(hour: u32, minute: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 25, hour, minute, 0)
        .single()
        .expect("测试日期应能构造本地时刻")
        .timestamp_millis()
}

/// 次日的同一时刻。
fn tomorrow(hour: u32, minute: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 25, hour, minute, 0)
        .single()
        .expect("测试日期应能构造本地时刻")
        .checked_add_days(Days::new(1))
        .expect("日期应能加一天")
        .timestamp_millis()
}

/// 固件里的 r2：间隔 45 分钟、生效时段 09:30–18:00 的弹窗提醒。
fn r2() -> Reminder {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    data.reminders_saved
        .into_iter()
        .find(|item| item.id == "r2")
        .expect("固件里应有 r2")
}

/// R03-06：间隔按当前单位换算后夹到 5–180 分钟。
#[test]
fn rule_r03_06_gap_unit_boundaries() {
    let mut reminder = create("r1".to_string(), ReminderKind::Lock);
    assert_eq!(reminder.gap_unit, Some(DurationUnit::Min), "默认单位为分钟");

    for (raw, expected) in [(200_u32, 180_u32), (0, 5), (4, 5), (5, 5)] {
        set_field(&mut reminder, ReminderField::Gap(raw)).unwrap();
        assert_eq!(
            reminder.gap, expected,
            "分钟输入 {raw} 应换算并夹到 {expected}"
        );
    }

    reminder.gap = 120;
    set_field(&mut reminder, ReminderField::GapUnit(DurationUnit::Hour)).unwrap();
    assert_eq!(
        reminder.gap_unit,
        Some(DurationUnit::Hour),
        "120 分钟可整除成小时"
    );
    set_field(&mut reminder, ReminderField::Gap(1)).unwrap();
    assert_eq!(reminder.gap, 60, "1 小时应换算成 60 分钟");

    set_field(&mut reminder, ReminderField::GapUnit(DurationUnit::Sec)).unwrap();
    set_field(&mut reminder, ReminderField::Gap(10)).unwrap();
    assert_eq!(reminder.gap, 5, "10 秒不足 1 分钟，应按最短 5 分钟处理");

    assert!((5..=180).contains(&reminder.gap), "换算结果必须落在 5–180");
}

/// R03-07：间隔提醒只在生效时段内触发，时段外不排进当天。
#[test]
fn rule_r03_07_interval_only_within_window() {
    let r2 = r2();
    assert_eq!(r2.mode, ReminderMode::Interval);
    assert_eq!((r2.from.as_str(), r2.to.as_str()), ("09:30", "18:00"));

    // 时段开始前（09:00）加载：下一次按间隔落在 09:45，09:00 本身不触发。
    let mut before = Scheduler::default();
    before.reschedule_all(std::slice::from_ref(&r2), &config(), at(9, 0));
    assert_eq!(
        before.next_fire().get("r2").copied(),
        Some(at(9, 45)),
        "间隔 45 分钟应在 09:45 触发"
    );
    assert!(
        before
            .tick(std::slice::from_ref(&r2), &config(), at(9, 0), false)
            .is_empty(),
        "生效时段开始前不应触发"
    );

    // 时段内到达 45 分钟节点：正常触发弹窗。
    let mut inside = Scheduler::default();
    inside.reschedule_all(std::slice::from_ref(&r2), &config(), at(9, 30));
    assert_eq!(
        inside.tick(std::slice::from_ref(&r2), &config(), at(10, 15), false),
        vec![SchedulerEvent::Fire {
            reminder_id: "r2".to_string(),
            plan: FirePlan::Popup,
        }],
        "10:15 是 09:30 之后的第一个 45 分钟节点，应触发"
    );

    // 时段结束时刻（18:00，不含）加载：下一次应顺延到次日时段起点。
    let mut after = Scheduler::default();
    after.reschedule_all(std::slice::from_ref(&r2), &config(), at(18, 0));
    assert_eq!(
        after.next_fire().get("r2").copied(),
        Some(tomorrow(9, 30)),
        "时段外应把下一次触发顺延到次日 09:30"
    );
    assert!(
        after
            .tick(std::slice::from_ref(&r2), &config(), at(18, 0), false)
            .is_empty(),
        "18:00 是时段终点，不应触发"
    );
    assert!(
        after
            .tick(std::slice::from_ref(&r2), &config(), at(18, 30), false)
            .is_empty(),
        "18:30 已在时段外，不应触发"
    );
}
