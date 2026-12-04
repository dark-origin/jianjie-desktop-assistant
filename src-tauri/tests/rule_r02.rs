//! 需求 02 的纯规则用例：四组热键、跨夜暂停时段、时长与音量的上下限。
//!
//! 设置页签切换、按钮置灰等界面行为由前端覆盖；这里只断言 `domain::settings`
//! 与 `domain::clock` 能脱离窗口验证的部分。

use jianjie_desktop_assistant_lib::domain::clock::in_window;
use jianjie_desktop_assistant_lib::domain::model::AppConfig;
use jianjie_desktop_assistant_lib::domain::settings::{
    HotkeyKey, SettingValue, set_hotkey, snap_volume, write_value,
};

/// 默认配置：暂停时段 12:00–13:30、休息 20 分钟、音量 60。
fn config() -> AppConfig {
    AppConfig::default()
}

/// R02-09：四组热键各自替换互不覆盖；必须带修饰键、至少两个按键。
#[test]
fn rule_r02_09_hotkey_four_slots_independent() {
    let mut cfg = config();
    let board = vec!["Ctrl".to_string(), "Alt".to_string(), "K".to_string()];
    let task = vec!["Ctrl".to_string(), "Shift".to_string(), "Y".to_string()];
    set_hotkey(&mut cfg, HotkeyKey::Board, &board).unwrap();
    set_hotkey(&mut cfg, HotkeyKey::Task, &task).unwrap();

    assert_eq!(cfg.board_hotkey, board, "看板热键应更新为新组合");
    assert_eq!(cfg.task_hotkey, task, "今日任务热键应更新为新组合");
    assert_eq!(
        cfg.lock_hotkey,
        vec!["Ctrl", "Alt", "L"],
        "改看板与今日任务不应影响立即锁屏热键"
    );
    assert_eq!(
        cfg.pause_hotkey,
        vec!["Ctrl", "Alt", "P"],
        "改看板与今日任务不应影响暂停热键"
    );

    let single = vec!["K".to_string()];
    assert_eq!(
        set_hotkey(&mut cfg, HotkeyKey::Lock, &single)
            .unwrap_err()
            .code,
        "hotkey-too-short",
        "只按一个普通键应被拒绝"
    );
    let modifier_only = vec!["Ctrl".to_string()];
    assert_eq!(
        set_hotkey(&mut cfg, HotkeyKey::Lock, &modifier_only)
            .unwrap_err()
            .code,
        "hotkey-too-short",
        "只按修饰键应继续等待组合键"
    );
    let no_modifier = vec!["A".to_string(), "B".to_string()];
    assert_eq!(
        set_hotkey(&mut cfg, HotkeyKey::Lock, &no_modifier)
            .unwrap_err()
            .code,
        "hotkey-modifier",
        "不带 Ctrl/Alt/Shift 的组合应被拒绝"
    );
    assert_eq!(
        cfg.lock_hotkey,
        vec!["Ctrl", "Alt", "L"],
        "被拒绝时热键保持原值"
    );
}

/// R02-10：暂停时段支持跨夜；起止相同视为没有时段。
#[test]
fn rule_r02_10_pause_window_cross_midnight() {
    assert!(
        !in_window("22:00", "08:00", 21 * 60 + 59),
        "21:59 不在时段内"
    );
    assert!(in_window("22:00", "08:00", 22 * 60), "22:00 是时段起点，含");
    assert!(
        in_window("22:00", "08:00", 23 * 60 + 59),
        "23:59 在跨夜时段内"
    );
    assert!(in_window("22:00", "08:00", 0), "00:00 在跨夜时段内");
    assert!(
        in_window("22:00", "08:00", 7 * 60 + 59),
        "07:59 在跨夜时段内"
    );
    assert!(
        !in_window("22:00", "08:00", 8 * 60),
        "08:00 是时段终点，不含"
    );
    assert!(
        !in_window("12:00", "12:00", 12 * 60),
        "起止相同视为没有时段，不整天暂停"
    );
}

/// R02-13：休息时长 1–180 分钟、音量 0–100 且按 5 步进。
#[test]
fn rule_r02_13_duration_and_volume_bounds() {
    let mut draft = config();
    let mut applied = config();
    for (raw, expected) in [(0_i64, 1_u32), (1, 1), (180, 180), (181, 180), (-5, 1)] {
        write_value(&mut draft, &mut applied, SettingValue::Duration(raw)).unwrap();
        assert_eq!(draft.duration, expected, "休息时长 {raw} 应夹到 {expected}");
    }

    for (raw, expected) in [(-10_i64, 0_u8), (3, 5), (7, 5), (100, 100), (105, 100)] {
        assert_eq!(snap_volume(raw), expected, "音量 {raw} 应吸附到 {expected}");
        write_value(&mut draft, &mut applied, SettingValue::Volume(raw)).unwrap();
        assert_eq!(draft.volume, expected, "写入音量 {raw} 后应为 {expected}");
        assert_eq!(
            draft.volume % 5,
            0,
            "音量结果必须是 5 的整数倍，实际 {}",
            draft.volume
        );
    }
    assert_eq!(
        config().volume,
        60,
        "默认音量仍是 60，写入草稿不影响出厂默认"
    );
}
