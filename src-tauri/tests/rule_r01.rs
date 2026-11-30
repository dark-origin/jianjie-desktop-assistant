//! 需求 01 中落在纯 Rust 规则层的用例：暂停状态文字与托盘圆点四态。
//!
//! 托盘、任务栏与窗口开关属于 app 层的系统交互（`app::tray` / `app::windows`），
//! 需要真机验证，不在本文件覆盖。状态文字与圆点优先级是 `domain::text` 的纯函数，
//! 因此可以逐值断言。

use jianjie_desktop_assistant_lib::domain::model::{PauseSource, TrayDotState};
use jianjie_desktop_assistant_lib::domain::text::{dot_state, pause_status_text};

/// R01-06：暂停状态文字只取五种取值，互不相同且没有空串。
#[test]
fn rule_r01_06_pause_text_five_values() {
    let cases = [
        (None, false, "运行中"),
        (Some(PauseSource::Manual), false, "已暂停"),
        (Some(PauseSource::Stage), false, "全屏播放中"),
        (Some(PauseSource::Window), true, "暂停到 13:30"),
        (None, true, "时段内自动暂停"),
    ];
    let mut texts = Vec::new();
    for (reason, in_window, expected) in cases {
        let text = pause_status_text(reason, in_window, false, "13:30");
        assert_eq!(text, expected, "暂停来源 {reason:?} 的状态文字应逐字一致");
        assert!(!text.is_empty(), "状态文字不应为空串");
        texts.push(text);
    }
    let mut unique = texts.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        texts.len(),
        "五种状态文字应互不相同，实际为 {texts:?}"
    );
}

/// R01-07：托盘圆点四态——运行中绿、到点橙、暂停灰、健康锁屏绿带光晕。
#[test]
fn rule_r01_07_dot_state_four_states() {
    assert_eq!(
        dot_state(false, false, false),
        TrayDotState::Normal,
        "运行中显示常态绿点"
    );
    assert_eq!(
        dot_state(false, false, true),
        TrayDotState::Reminding,
        "有提醒到点显示橙点"
    );
    assert_eq!(
        dot_state(false, true, false),
        TrayDotState::Paused,
        "暂停显示灰点"
    );
    assert_eq!(
        dot_state(true, false, false),
        TrayDotState::Eyecare,
        "健康锁屏显示护眼绿点"
    );
    assert_ne!(
        dot_state(true, false, false),
        dot_state(false, false, true),
        "护眼态与提醒态必须是不同取值"
    );
}
