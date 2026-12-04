//! 需求 03 新增规则：每条弹窗提醒可单独设置弹窗位置，未设置时回退到全局位置。

use jianjie_desktop_assistant_lib::domain::model::{
    PopupPosition, Reminder, ReminderKind,
};
use jianjie_desktop_assistant_lib::domain::reminder::{ReminderField, create, set_field};

/// 一条新建的弹窗提醒。
fn popup() -> Reminder {
    create("r-new".to_string(), ReminderKind::Popup)
}

#[test]
fn rule_r03_new_reminder_follows_global_position() {
    let reminder = popup();
    assert_eq!(
        reminder.position, None,
        "新增提醒不应自带位置，默认跟随全局设置"
    );
}

#[test]
fn rule_r03_position_field_sets_and_clears() {
    let mut reminder = popup();

    set_field(
        &mut reminder,
        ReminderField::Position("topLeft".to_string()),
    )
    .expect("合法位置应写入成功");
    assert_eq!(
        reminder.position,
        Some(PopupPosition::TopLeft),
        "写入后应记住本条提醒的位置"
    );

    set_field(&mut reminder, ReminderField::Position(String::new()))
        .expect("空串表示跟随全局");
    assert_eq!(reminder.position, None, "空串应清回跟随全局");
}

#[test]
fn rule_r03_unknown_position_is_rejected() {
    let mut reminder = popup();
    let result = set_field(
        &mut reminder,
        ReminderField::Position("nowhere".to_string()),
    );
    assert!(result.is_err(), "未知位置应被拒绝");
    assert_eq!(reminder.position, None, "校验失败不应改动原值");
}
