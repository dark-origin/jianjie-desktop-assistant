//! 需求 10 中尚未被现有测试覆盖的今日清单规则：新增行 80 字、详情标题不限长、
//! 层级夹到三级、空清单 0 / 0 与清空已完成。

use jianjie_desktop_assistant_lib::app::commands::task_shared::{self, TaskItem};
use jianjie_desktop_assistant_lib::app::commands::today_cmd;
use jianjie_desktop_assistant_lib::domain::task_tree::{TaskLevel, MAX_QUICK_TITLE_CHARS};

/// 用 JSON 构造扁平今日清单。
fn items(value: serde_json::Value) -> Vec<TaskItem> {
    task_shared::parse_items(&value).expect("今日清单 JSON 应能解析")
}

/// R10-02 / B-01：空串与纯空格不新增；80 字保留，81 字被截到 80。
#[test]
fn rule_r10_02_add_row_limits() {
    let mut list = items(serde_json::json!([]));
    assert_eq!(
        today_cmd::op_add(&mut list, "").unwrap_err().code,
        "task-title-empty",
        "空串不新增"
    );
    assert_eq!(
        today_cmd::op_add(&mut list, "   ").unwrap_err().code,
        "task-title-empty",
        "纯空格不新增"
    );
    assert!(list.is_empty(), "被拒绝时清单不变");

    let eighty = "任".repeat(MAX_QUICK_TITLE_CHARS);
    today_cmd::op_add(&mut list, &eighty).unwrap();
    assert_eq!(list.len(), 1, "80 字应成功新增一条");
    assert_eq!(list[0].title.chars().count(), 80);

    let eighty_one = "任".repeat(MAX_QUICK_TITLE_CHARS + 1);
    today_cmd::op_add(&mut list, &eighty_one).unwrap();
    assert_eq!(list.len(), 2, "81 字也只新增一条");
    assert_eq!(
        list[1].title.chars().count(),
        MAX_QUICK_TITLE_CHARS,
        "第 81 个字应被丢弃"
    );
}

/// R10-03：80 字限制只作用于新增行，详情弹窗可以保存超长标题。
#[test]
fn rule_r10_03_detail_title_allows_long() {
    let mut list = items(serde_json::json!([
        { "id": "n1", "title": "原标题", "level": 1, "done": false }
    ]));
    let long = "长".repeat(120);
    today_cmd::op_rename(&mut list, &"n1".to_string(), &long).expect("详情标题不限长");
    assert_eq!(list[0].title.chars().count(), 120, "120 字应完整保存");
    assert_eq!(
        today_cmd::op_rename(&mut list, &"n1".to_string(), "   ")
            .unwrap_err()
            .code,
        "task-title-empty",
        "空标题仍然拒绝"
    );
    assert_eq!(list[0].title.chars().count(), 120, "被拒绝时原标题不变");
}

/// R10-04：层级最多三级，越界值夹到三级。
#[test]
fn rule_r10_04_levels_clamp_at_three() {
    assert_eq!(TaskLevel::from_depth(1), TaskLevel::First);
    assert_eq!(TaskLevel::from_depth(3), TaskLevel::Third);
    assert_eq!(
        TaskLevel::from_depth(4),
        TaskLevel::Third,
        "第 4 级应压回第 3 级"
    );
    let item = TaskItem::new("x".to_string(), "任务", 9, false);
    assert_eq!(item.depth(), 3, "扁平任务的层级也夹到 3");
}

/// R10-13 / B-04：空清单显示 0 / 0，清空全部后同样回到 0 / 0。
#[test]
fn rule_r10_13_empty_list_zero_counts() {
    let empty = items(serde_json::json!([]));
    let view = task_shared::today_view_at(&empty, false, 1_764_000_000_000);
    assert_eq!((view.done, view.total), (0, 0), "空清单完成数为 0 / 0");
    assert!(
        view.date_text.contains(" 月 ") && view.date_text.contains(" · 周"),
        "空清单仍显示日期，实际为 {}",
        view.date_text
    );
    assert!(view.markdown_text.is_empty(), "空清单的 Markdown 为空串");

    let mut cleared = items(serde_json::json!([
        { "id": "n1", "title": "甲", "level": 1, "done": true },
        { "id": "n2", "title": "乙", "level": 1, "done": true }
    ]));
    let removed = today_cmd::op_clear_completed(&mut cleared);
    assert_eq!(removed, 2, "两条已完成记录都被移除");
    let view = task_shared::today_view_at(&cleared, false, 1_764_000_000_000);
    assert_eq!((view.done, view.total), (0, 0), "清空后完成数回到 0 / 0");
}

/// R10-12：清空已完成直接移除，不确认，只动完成项。
#[test]
fn rule_r10_12_clear_completed_keeps_unfinished() {
    let mut list = items(serde_json::json!([
        { "id": "n1", "title": "未完成", "level": 1, "done": false },
        { "id": "n1a", "title": "子任务", "level": 2, "done": false },
        { "id": "n2", "title": "已完成", "level": 1, "done": true }
    ]));
    let removed = today_cmd::op_clear_completed(&mut list);
    assert_eq!(removed, 1, "只移除已完成的一条");
    assert_eq!(
        list.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
        vec!["n1", "n1a"],
        "未完成任务与其子任务保留"
    );
    let view = task_shared::today_view_at(&list, false, 1_764_000_000_000);
    assert_eq!((view.done, view.total), (0, 2), "完成数按剩余条目重算");
}
