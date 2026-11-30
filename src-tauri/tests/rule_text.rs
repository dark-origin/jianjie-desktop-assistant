//! `domain::text` 文案函数的集成测试。
//!
//! 覆盖时长格式化、五种暂停状态文字、五种退出提示、提醒节奏说明、
//! 弹窗落点中文名与托盘圆点四态优先级。文案与前端逐字一致，
//! 因此断言用精确字符串相等，而不是包含关系。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, DurationUnit, ExitMethod, PauseSource, PopupPosition, Reminder, SharedData,
    TrayDotState,
};
use jianjie_desktop_assistant_lib::domain::text::{
    dot_state, exit_hint, fmt_clock, fmt_span, pause_status_text, position_label, schedule_text,
};

/// 固件由 `tools/dump-seed.ts` 从 `createSeedState()` 导出，入库后不再改动。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 反序列化整份共享数据固件。
fn shared() -> SharedData {
    serde_json::from_str(SEED_FIXTURE).expect("固件应能反序列化")
}

/// 取固件里已生效的设置。
fn config() -> AppConfig {
    shared().config_applied
}

/// 按 id 取固件里的一条提醒，找不到就失败。
fn reminder(id: &str) -> Reminder {
    shared()
        .reminders_saved
        .into_iter()
        .find(|item| item.id == id)
        .expect("固件里应有该提醒")
}

/// 规则 R08-05：剩余时间按 `mm:ss` 显示，零与负数都钳到 `00:00`。
#[test]
fn rule_r08_05_fmt_clock_basic() {
    assert_eq!(fmt_clock(0.0), "00:00", "0 秒应显示 00:00");
    assert_eq!(fmt_clock(65.0), "01:05", "65 秒应显示 01:05");
    assert_eq!(fmt_clock(-3.0), "00:00", "负数应钳到 00:00");
}

/// 规则 R08-05：秒数按四舍五入换算，跨到整分钟时进位。
#[test]
fn rule_r08_05_fmt_clock_rounds_seconds() {
    assert_eq!(fmt_clock(59.6), "01:00", "59.6 秒四舍五入后应显示 01:00");
    assert_eq!(
        fmt_clock(3599.6),
        "60:00",
        "3599.6 秒四舍五入成 3600 秒后按 mm:ss 应显示 60:00"
    );
}

/// 规则 R08-05：不足一分钟的时长用「N 秒」，包含零。
#[test]
fn rule_r08_05_fmt_span_seconds() {
    assert_eq!(fmt_span(7.0), "7 秒", "7 秒应显示「7 秒」");
    assert_eq!(fmt_span(0.0), "0 秒", "0 秒应显示「0 秒」");
}

/// 规则 R08-05：整分钟且无余秒时只用「N 分钟」。
#[test]
fn rule_r08_05_fmt_span_whole_minutes() {
    assert_eq!(fmt_span(120.0), "2 分钟", "120 秒应显示「2 分钟」");
}

/// 规则 R08-05：有分有秒时用「N 分 M 秒」。
#[test]
fn rule_r08_05_fmt_span_minutes_and_seconds() {
    assert_eq!(fmt_span(200.0), "3 分 20 秒", "200 秒应显示「3 分 20 秒」");
}

/// 规则 R01-06 / R06-07：没有暂停来源且不在暂停时段时显示「运行中」。
#[test]
fn rule_r01_06_pause_text_running() {
    assert_eq!(
        pause_status_text(None, false, false, "13:30"),
        "运行中",
        "无暂停来源且不在时段内应显示「运行中」"
    );
}

/// 规则 R06-08：落在暂停时段内且未手动恢复时显示「时段内自动暂停」。
#[test]
fn rule_r06_08_pause_text_window_auto() {
    assert_eq!(
        pause_status_text(None, true, false, "13:30"),
        "时段内自动暂停",
        "时段内自动暂停应显示「时段内自动暂停」"
    );
}

/// 规则 R06-11：本时段已手动恢复过时，不再显示时段暂停，回到「运行中」。
#[test]
fn rule_r06_11_pause_text_window_suppressed() {
    assert_eq!(
        pause_status_text(None, true, true, "13:30"),
        "运行中",
        "本时段已手动恢复后应显示「运行中」"
    );
}

/// 规则 R06-09：舞台全屏播放这一层暂停显示「全屏播放中」。
#[test]
fn rule_r06_09_pause_text_stage() {
    assert_eq!(
        pause_status_text(Some(PauseSource::Stage), false, false, "13:30"),
        "全屏播放中",
        "全屏暂停应显示「全屏播放中」"
    );
}

/// 规则 R06-10：手动暂停显示「已暂停」。
#[test]
fn rule_r06_10_pause_text_manual() {
    assert_eq!(
        pause_status_text(Some(PauseSource::Manual), false, false, "13:30"),
        "已暂停",
        "手动暂停应显示「已暂停」"
    );
}

/// 规则 R06-08：时段暂停带上时段结束文字，格式为「暂停到 HH:MM」。
#[test]
fn rule_r06_08_pause_text_window_until() {
    assert_eq!(
        pause_status_text(Some(PauseSource::Window), true, false, "13:30"),
        "暂停到 13:30",
        "时段暂停应显示「暂停到 13:30」"
    );
}

/// 规则 R08-21：五种退出方式的底部提示文案逐字固定。
#[test]
fn rule_r08_21_exit_hint_five_methods() {
    let cases = [
        (ExitMethod::Button, "点击右上角「退出」返回工作现场"),
        (ExitMethod::Esc, "按 ESC 退出"),
        (ExitMethod::Click, "单击空白处退出"),
        (ExitMethod::DoubleClick, "双击空白处退出"),
        (ExitMethod::Hotkey, "按 Ctrl + Alt + L 退出"),
    ];
    for (method, expected) in cases {
        let mut cfg = config();
        cfg.exit_method = method;
        assert_eq!(
            exit_hint(&cfg),
            expected,
            "退出方式 {:?} 的提示文案应逐字相等",
            method
        );
    }
}

/// 规则 R03-01：间隔型提醒的节奏说明取间隔与生效时段（固件 r2）。
#[test]
fn rule_r03_01_schedule_text_interval() {
    assert_eq!(
        schedule_text(&reminder("r2")),
        "间隔提醒 · 每 45 分钟（09:30–18:00）",
        "r2 为每 45 分钟、09:30–18:00 的间隔提醒"
    );
}

/// 规则 R03-01：定时型提醒的节奏说明以「定时提醒 · 」开头并带时间点。
#[test]
fn rule_r03_01_schedule_text_fixed() {
    let text = schedule_text(&reminder("r1"));
    assert!(
        text.starts_with("定时提醒 · "),
        "定时提醒说明应以「定时提醒 · 」开头，实际为 {text}"
    );
    assert!(
        text.contains("12:30"),
        "说明里应包含时间点 12:30，实际为 {text}"
    );
}

/// 规则 R03-09：一组时间都没有的定时提醒显示「定时提醒 · 未设置」。
#[test]
fn rule_r03_09_schedule_text_empty_times() {
    let mut r1 = reminder("r1");
    r1.times.clear();
    assert_eq!(
        schedule_text(&r1),
        "定时提醒 · 未设置",
        "时间点为空时应显示「未设置」"
    );
}

/// 规则 R03-06：小时单位的间隔按小时换算，且不出现多余的小数 0。
#[test]
fn rule_r03_06_schedule_text_hour_unit() {
    let mut r2 = reminder("r2");
    r2.gap = 120;
    r2.gap_unit = Some(DurationUnit::Hour);
    let text = schedule_text(&r2);
    assert_eq!(
        text, "间隔提醒 · 每 2 小时（09:30–18:00）",
        "120 分钟按小时单位应显示「每 2 小时」"
    );
    assert!(
        !text.contains("2.00"),
        "换算结果不应出现 2.00，实际为 {text}"
    );
}

/// 规则 R02-08：弹窗位置五个取值的中文名逐字固定。
#[test]
fn rule_r02_08_position_label_five_values() {
    assert_eq!(position_label(PopupPosition::BottomRight), "桌面右下角");
    assert_eq!(position_label(PopupPosition::BottomLeft), "桌面左下角");
    assert_eq!(position_label(PopupPosition::TopRight), "桌面右上角");
    assert_eq!(position_label(PopupPosition::TopLeft), "桌面左上角");
    assert_eq!(position_label(PopupPosition::Center), "屏幕中央");
}

/// 规则 R01-07：托盘圆点优先级为护眼播放 > 暂停 > 提醒中 > 常态。
#[test]
fn rule_r01_07_dot_state_priority() {
    assert_eq!(
        dot_state(true, true, true),
        TrayDotState::Eyecare,
        "锁屏进行中应优先显示护眼态"
    );
    assert_eq!(
        dot_state(false, true, true),
        TrayDotState::Paused,
        "暂停应优先于提醒中"
    );
    assert_eq!(
        dot_state(false, false, true),
        TrayDotState::Reminding,
        "有卡片弹出且未暂停时应显示提醒态"
    );
    assert_eq!(
        dot_state(false, false, false),
        TrayDotState::Normal,
        "无任何状态时应显示常态"
    );
}
