//! 模板、看板与今日清单命令层的集成测试。
//!
//! 用例走完整链路：共享域 JSON → 反序列化 → 领域规则 → 序列化回 JSON，
//! 覆盖勾选连带、完成排序、删除级联与三级上限反例。

use serde_json::{Value, json};

use jianjie_desktop_assistant_lib::app::commands::task_shared::{
    self, BoardData, TaskItem, TemplateData,
};
use jianjie_desktop_assistant_lib::app::commands::{board_cmd, today_cmd, tpl_cmd};

/// 把共享域 JSON 里的任务数组解析成扁平任务。
fn items_of(value: &Value) -> Vec<TaskItem> {
    task_shared::parse_items(value).expect("任务 JSON 应能解析")
}

/// 把扁平任务序列化回共享域 JSON。
fn value_of(items: &[TaskItem]) -> Value {
    serde_json::to_value(items).expect("任务应能序列化")
}

/// 把模板 JSON 解析成模板结构。
fn templates_of(value: &Value) -> Vec<TemplateData> {
    task_shared::parse_templates(value).expect("模板 JSON 应能解析")
}

/// 把看板 JSON 解析成看板结构。
fn board_of(value: &Value) -> BoardData {
    task_shared::parse_board(value).expect("看板 JSON 应能解析")
}

/// 扁平清单里的任务 id 顺序。
fn ids(items: &[TaskItem]) -> Vec<String> {
    items.iter().map(|item| item.id.clone()).collect()
}

/// 扁平清单里的任务标题顺序。
fn titles(items: &[TaskItem]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

#[test]
fn today_toggle_cascades_and_moves_completed_to_end() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "写周报", "level": 1, "done": false },
        { "id": "a1", "title": "收集数据", "level": 2, "done": false },
        { "id": "a2", "title": "写结论", "level": 2, "done": false },
        { "id": "b", "title": "整理桌面", "level": 1, "done": false }
    ]));

    today_cmd::op_toggle(&mut items, &"a".to_string()).expect("勾选应成功");

    assert_eq!(
        ids(&items),
        vec!["b", "a", "a1", "a2"],
        "完成的分支排到末尾"
    );
    assert!(!items[0].done);
    assert!(
        items[1..].iter().all(|item| item.done),
        "父任务连带子任务一起完成"
    );

    let value = value_of(&items);
    let view = task_shared::today_view_at(&items_of(&value), false, 1_764_000_000_000);
    assert_eq!((view.done, view.total), (3, 4));
    assert!(view.date_text.contains(" 月 ") && view.date_text.contains(" · 周"));
    let stats = view.items[1]
        .children
        .as_ref()
        .expect("父任务应有子任务统计");
    assert_eq!((stats.done, stats.total), (2, 2));
    assert!(view.markdown_text.starts_with("- [ ] 整理桌面"));
}

#[test]
fn today_add_rejects_empty_title_and_truncates_quick_input() {
    let mut items = items_of(&json!([]));
    let err = today_cmd::op_add(&mut items, "   ").expect_err("空标题应失败");
    assert_eq!(err.code, "task-title-empty");

    let long = "字".repeat(120);
    today_cmd::op_add(&mut items, &long).expect("正常标题应成功");
    assert_eq!(items_of(&value_of(&items)).len(), 1);
    assert_eq!(items_of(&value_of(&items))[0].title.chars().count(), 80);
}

#[test]
fn today_markdown_roundtrip_keeps_levels_and_done_state() {
    let mut items = items_of(&json!([]));
    today_cmd::op_load_markdown(&mut items, "- [ ] 一级\n  - [x] 二级\n    - 三级\n");

    assert_eq!(items.len(), 3);
    assert_eq!(
        items.iter().map(|item| item.level).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(items[1].done);

    let reparsed = items_of(&value_of(&items));
    assert_eq!(
        task_shared::markdown_of(&reparsed),
        "- [ ] 一级\n  - [x] 二级\n    - [ ] 三级"
    );
}

#[test]
fn today_add_child_stops_at_third_level() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "一级", "level": 1, "done": false },
        { "id": "a1", "title": "二级", "level": 2, "done": false },
        { "id": "a2", "title": "三级", "level": 3, "done": false }
    ]));

    today_cmd::op_add_child(&mut items, &"a".to_string()).expect("二级任务还能加子任务");
    assert_eq!(
        items.iter().map(|item| item.level).collect::<Vec<_>>(),
        vec![1, 2, 3, 2]
    );

    let err =
        today_cmd::op_add_child(&mut items, &"a2".to_string()).expect_err("三级任务不能再加子任务");
    assert_eq!(err.code, "task-depth-limit");
}

#[test]
fn today_delete_removes_subtree_and_clear_keeps_unfinished() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "写周报", "level": 1, "done": true },
        { "id": "a1", "title": "收集数据", "level": 2, "done": true },
        { "id": "b", "title": "整理桌面", "level": 1, "done": false }
    ]));

    let removed = today_cmd::op_remove(&mut items, &"a".to_string()).expect("删除应成功");
    assert_eq!(removed, 1);
    assert_eq!(ids(&items), vec!["b"]);

    let cleared = today_cmd::op_clear_completed(&mut items);
    assert_eq!(cleared, 0, "剩下的未完成任务不该被清掉");
    assert_eq!(items.len(), 1);
}

#[test]
fn templates_chain_edits_items_and_captures_today() {
    let mut templates = templates_of(&json!([
        {
            "id": "tp1",
            "name": "例会日",
            "items": [
                { "id": "a", "title": "写周报", "level": 1, "done": false },
                { "id": "a1", "title": "收集数据", "level": 2, "done": false }
            ]
        }
    ]));
    let template = &mut templates[0];

    tpl_cmd::op_item_add(template, "整理桌面").expect("加条目应成功");
    assert_eq!(template.items.len(), 3);
    tpl_cmd::op_item_toggle(template, &"a".to_string()).expect("勾选应成功");
    assert_eq!(
        titles(&template.items),
        vec!["整理桌面", "写周报", "收集数据"],
        "同级未完成条目排到已完成的写周报之前"
    );
    assert_eq!(template.items[0].level, 1, "加进来的条目是一级");

    let value = serde_json::to_value(&templates).expect("模板应能序列化");
    let reparsed = templates_of(&value);
    assert_eq!(reparsed[0].items.len(), 3);

    let today = items_of(&json!([
        { "id": "t1", "title": "写周报", "level": 1, "done": false },
        { "id": "t2", "title": "喝水", "level": 1, "done": false }
    ]));
    let mut captured = reparsed;
    let id = tpl_cmd::op_capture(&mut captured, &today).expect("今日有任务时应生成模板");
    let made = captured
        .iter()
        .find(|item| item.id == id)
        .expect("新模板应存在");
    assert_eq!(made.name, "今日清单 2 条");
    assert!(
        made.items.iter().all(|item| !item.done),
        "生成模板不复制完成状态"
    );
}

#[test]
fn templates_child_limit_and_append_skips_duplicates() {
    let mut template = templates_of(&json!([
        {
            "id": "tp1",
            "name": "深度",
            "items": [
                { "id": "a", "title": "一级", "level": 1, "done": false },
                { "id": "a1", "title": "二级", "level": 2, "done": false },
                { "id": "a2", "title": "三级", "level": 3, "done": false }
            ]
        }
    ]))
    .remove(0);

    let err = tpl_cmd::op_item_child(&mut template, &"a2".to_string())
        .expect_err("三级条目不能再加子任务");
    assert_eq!(err.code, "task-depth-limit");

    let mut today = items_of(&json!([
        { "id": "t1", "title": "一级", "level": 1, "done": false }
    ]));
    let checked = task_shared::default_checked(&template, &today);
    assert_eq!(checked.len(), 2, "今日已有的同名条目不默认勾选");
    let (added, skipped) = tpl_cmd::append_to_today(&checked, &template, &mut today);
    assert_eq!((added, skipped), (2, 0), "未勾选的同名条目不计入跳过");
    assert_eq!(today[1].level, 1, "没有勾选的父条目时按一级追加");
    assert_eq!(today[2].level, 2, "子条目按相对关系降一级");
}

#[test]
fn board_toggle_cascades_and_serializes_back() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "今日重点",
            "color": "#07C160",
            "folded": false,
            "mode": "card",
            "tasks": [
                { "id": "a", "title": "写周报", "level": 1, "done": false },
                { "id": "a1", "title": "收集数据", "level": 2, "done": false },
                { "id": "b", "title": "整理桌面", "level": 1, "done": false }
            ]
        }],
        "laneWidth": 360
    }));

    board_cmd::toggle_lane_task(&mut board.lanes[0], &"a".to_string()).expect("勾选应成功");
    board_cmd::add_lane_task_child(&mut board.lanes[0], &"b".to_string(), "整理文件")
        .expect("二级子任务应成功");

    let value = serde_json::to_value(&board).expect("看板应能序列化");
    let reparsed = board_of(&value);
    let tasks = &reparsed.lanes[0].tasks;
    assert_eq!(
        titles(tasks),
        vec!["整理桌面", "整理文件", "写周报", "收集数据"]
    );
    assert!(tasks[2..].iter().all(|item| item.done));
    assert!(tasks[..2].iter().all(|item| !item.done));
    assert_eq!(tasks[1].level, 2);

    let view = task_shared::board_view(&reparsed);
    assert_eq!((view.done, view.total), (2, 4));
    assert!(view.lanes[0].md_text.starts_with("- [ ] 整理桌面"));
    assert!(view.lanes[0].md_text.contains("[x] 写周报"));

    let mut hidden = reparsed;
    hidden.hide_done = true;
    let hidden_view = task_shared::board_view(&hidden);
    assert!(!hidden_view.lanes[0].md_text.contains("写周报"));
    assert_eq!((hidden_view.done, hidden_view.total), (2, 4));
}

#[test]
fn board_task_depth_stops_at_third_level_and_import_roundtrips() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "深度",
            "color": "#576B95",
            "folded": false,
            "mode": "md",
            "tasks": [
                { "id": "a", "title": "一级", "level": 1, "done": false },
                { "id": "a1", "title": "二级", "level": 2, "done": false },
                { "id": "a2", "title": "三级", "level": 3, "done": false }
            ]
        }],
        "laneWidth": 360
    }));
    let err = board_cmd::add_lane_task_child(&mut board.lanes[0], &"a2".to_string(), "不能添加")
        .expect_err("三级任务不能再加子任务");
    assert_eq!(err.code, "task-depth-limit");

    board_cmd::apply_lane_markdown(&mut board.lanes[0], "- [x] 一级\n  - 二级\n");
    assert_eq!(board.lanes[0].tasks.len(), 2);
    assert!(board.lanes[0].tasks[0].done);
    assert_eq!(board.lanes[0].tasks[0].id, "a", "同下标复用原任务 id");

    let made = board_cmd::import_board(&mut board, "## 工作\n- [x] 写周报\n  - 收集\n", false)
        .expect("有效文本应导入");
    assert_eq!(made, (1, 2));
    assert_eq!(board.lanes.len(), 1);
    assert_eq!(board.lanes[0].name, "工作");
    assert!(board.lanes[0].tasks[0].done);

    let lanes = vec![board.lanes[0].to_domain()];
    let text = jianjie_desktop_assistant_lib::domain::markdown::to_board_markdown(&lanes);
    assert!(text.starts_with("# 计划任务"));
    assert!(text.contains("## 工作"));
    assert!(text.contains("- [x] 写周报"));
    assert!(board_cmd::import_board(&mut board, "   \n\n", false).is_none());
}

#[test]
fn board_move_lane_reorders_in_single_row() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "一", "color": "#07C160", "tasks": [] },
            { "id": "l2", "name": "二", "color": "#576B95", "tasks": [] },
            { "id": "l3", "name": "三", "color": "#A56A00", "tasks": [] },
            { "id": "l4", "name": "四", "color": "#6B6B6B", "tasks": [] }
        ],
        "laneWidth": 360
    }));

    assert!(board_cmd::move_lane(&mut board, &"l1".to_string(), 2.0));
    assert_eq!(ids_lanes(&board), vec!["l2", "l3", "l1", "l4"]);

    assert!(board_cmd::move_lane(&mut board, &"l1".to_string(), 9.0));
    assert_eq!(
        ids_lanes(&board),
        vec!["l2", "l3", "l4", "l1"],
        "越界位置落到末尾"
    );
}

#[test]
fn board_group_draft_applies_names_colors_and_order() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "旧名", "color": "#07C160", "tasks": [] },
            { "id": "l2", "name": "保留", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360
    }));
    let draft = vec![
        task_shared::GroupRow {
            id: "l2".into(),
            name: "改名".into(),
            color: "#C0392B".into(),
        },
        task_shared::GroupRow {
            id: "g9".into(),
            name: "   ".into(),
            color: "#7B5EA7".into(),
        },
    ];

    board_cmd::apply_group_draft(&mut board, &draft);
    assert_eq!(ids_lanes(&board), vec!["l2", "g9"]);
    assert_eq!(board.lanes[0].name, "改名");
    assert_eq!(board.lanes[0].color, "#C0392B");
    assert_eq!(
        board.lanes[1].name, "未命名分组",
        "空名称保存后变成未命名分组"
    );
}

/// 跨分组移动：子树整体迁移，层级整体平移，附加字段随每个节点一起搬到目标分组。
#[test]
fn board_move_task_moves_subtree_with_extras() {
    let mut board = board_of(&json!({
        "lanes": [
            {
                "id": "l1", "name": "今日重点", "color": "#07C160",
                "tasks": [
                    { "id": "a", "title": "写周报", "level": 1, "done": false },
                    { "id": "a1", "title": "收集数据", "level": 2, "done": false, "priority": "high", "due": "2026-11-20", "tags": ["数据"] },
                    { "id": "a1x", "title": "导出报表", "level": 3, "done": false, "priority": "low" },
                    { "id": "a2", "title": "写结论", "level": 2, "done": false },
                    { "id": "b", "title": "整理桌面", "level": 1, "done": false }
                ]
            },
            {
                "id": "l2", "name": "本周交付", "color": "#576B95",
                "tasks": [
                    { "id": "c", "title": "锁屏白噪音", "level": 1, "done": false },
                    { "id": "d", "title": "音量联动", "level": 1, "done": false }
                ]
            }
        ],
        "laneWidth": 360
    }));
    let before_total: usize = board.lanes.iter().map(|lane| lane.tasks.len()).sum();

    let outcome = board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"a1".to_string(),
        &"l2".to_string(),
        1,
    )
    .expect("移动应成功");
    assert_eq!(
        outcome,
        board_cmd::MovedTask::Moved {
            title: "收集数据".to_string(),
            target: "本周交付".to_string()
        }
    );

    let reparsed = board_of(&serde_json::to_value(&board).expect("看板应能序列化"));
    assert_eq!(
        ids(&reparsed.lanes[0].tasks),
        vec!["a", "a2", "b"],
        "源分组不再含被移子树"
    );
    assert_eq!(
        ids(&reparsed.lanes[1].tasks),
        vec!["c", "a1", "a1x", "d"],
        "整棵子树按目标下标插入，子任务紧跟父任务"
    );
    assert_eq!(
        reparsed.lanes[1]
            .tasks
            .iter()
            .map(|item| item.level)
            .collect::<Vec<_>>(),
        vec![1, 1, 2, 1],
        "被移任务变一级、其子任务随之平移为二级"
    );

    let moved = &reparsed.lanes[1].tasks[1];
    assert_eq!(
        moved.extra.get("priority"),
        Some(&json!("high")),
        "优先级随任务迁移"
    );
    assert_eq!(
        moved.extra.get("due"),
        Some(&json!("2026-11-20")),
        "截止日期随任务迁移"
    );
    assert_eq!(
        moved.extra.get("tags"),
        Some(&json!(["数据"])),
        "标签随任务迁移"
    );
    let child = &reparsed.lanes[1].tasks[2];
    assert_eq!(
        child.extra.get("priority"),
        Some(&json!("low")),
        "子任务字段同样迁移"
    );

    let after_total: usize = reparsed.lanes.iter().map(|lane| lane.tasks.len()).sum();
    assert_eq!(after_total, before_total, "移动前后任务总数不变");
}

/// 同组、目标分组不存在、任务不在源分组：都是空操作。
#[test]
fn board_move_task_same_lane_or_missing_is_noop() {
    let mut board = board_of(&json!({
        "lanes": [
            {
                "id": "l1", "name": "一", "color": "#07C160",
                "tasks": [
                    { "id": "a", "title": "甲", "level": 1, "done": false },
                    { "id": "b", "title": "乙", "level": 1, "done": false }
                ]
            },
            { "id": "l2", "name": "二", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360
    }));
    let snapshot = serde_json::to_value(&board).expect("看板应能序列化");

    let same = board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"a".to_string(),
        &"l1".to_string(),
        0,
    )
    .expect("同组不算错误");
    assert_eq!(same, board_cmd::MovedTask::SameLane);

    let no_lane = board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"a".to_string(),
        &"lx".to_string(),
        0,
    )
    .expect("分组缺失不算错误");
    assert_eq!(no_lane, board_cmd::MovedTask::Missing);

    let no_task = board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"zz".to_string(),
        &"l2".to_string(),
        0,
    )
    .expect("任务缺失不算错误");
    assert_eq!(no_task, board_cmd::MovedTask::Missing);

    assert_eq!(
        serde_json::to_value(&board).expect("看板应能序列化"),
        snapshot,
        "三种空操作都不改动数据"
    );
}

/// 移动后目标分组按「未完成在前、已完成在后」稳定重排。
#[test]
fn board_move_task_applies_completed_sort() {
    let mut board = board_of(&json!({
        "lanes": [
            {
                "id": "l1", "name": "一", "color": "#07C160",
                "tasks": [{ "id": "done-task", "title": "已完成", "level": 1, "done": true }]
            },
            {
                "id": "l2", "name": "二", "color": "#576B95",
                "tasks": [
                    { "id": "u1", "title": "未完成一", "level": 1, "done": false },
                    { "id": "u2", "title": "未完成二", "level": 1, "done": false }
                ]
            }
        ],
        "laneWidth": 360
    }));

    board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"done-task".to_string(),
        &"l2".to_string(),
        0,
    )
    .expect("移动应成功");

    assert_eq!(
        ids(&board.lanes[1].tasks),
        vec!["u1", "u2", "done-task"],
        "已完成任务被完成排序推到末尾，未完成任务保持原顺序"
    );
}

/// 源分组父任务在子任务被移走后按剩余子任务重算完成态。
#[test]
fn board_move_task_recomputes_source_parent() {
    let mut board = board_of(&json!({
        "lanes": [
            {
                "id": "l1", "name": "一", "color": "#07C160",
                "tasks": [
                    { "id": "p", "title": "父", "level": 1, "done": true },
                    { "id": "p1", "title": "已完成子", "level": 2, "done": true },
                    { "id": "p2", "title": "未完成子", "level": 2, "done": false }
                ]
            },
            { "id": "l2", "name": "二", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360
    }));

    board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"p1".to_string(),
        &"l2".to_string(),
        0,
    )
    .expect("移动应成功");

    let parent = board.lanes[0]
        .tasks
        .iter()
        .find(|item| item.id == "p")
        .expect("父任务还在");
    assert!(!parent.done, "剩余子任务未完成时父任务变回未完成");
    assert_eq!(
        ids(&board.lanes[0].tasks),
        vec!["p", "p2"],
        "父任务仍排在最前"
    );

    // 反过来：把剩下的 p2 也移走，父任务失去全部子任务后保留自身状态（仍为未完成），
    // 目标分组按完成排序把已完成的 p1 排到后面。
    board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"p2".to_string(),
        &"l2".to_string(),
        1,
    )
    .expect("移动应成功");
    let parent = board.lanes[0]
        .tasks
        .iter()
        .find(|item| item.id == "p")
        .expect("父任务还在");
    assert_eq!(
        ids(&board.lanes[0].tasks),
        vec!["p"],
        "父任务失去全部子任务后单独留在源分组"
    );
    assert!(!parent.done, "失去全部子任务后保留自身未完成状态");
    assert_eq!(
        ids(&board.lanes[1].tasks),
        vec!["p2", "p1"],
        "完成排序把已完成的 p1 排到后面"
    );
}

/// 目标组含二三级任务时，下标按一级任务序号解释：插到该一级任务整棵树之后。
#[test]
fn board_move_task_index_counts_root_tasks_not_flat_rows() {
    let mut board = board_of(&json!({
        "lanes": [
            {
                "id": "l1", "name": "一", "color": "#07C160",
                "tasks": [{ "id": "a", "title": "待移动", "level": 1, "done": false }]
            },
            {
                "id": "l2", "name": "二", "color": "#576B95",
                "tasks": [
                    { "id": "c", "title": "甲", "level": 1, "done": false },
                    { "id": "c1", "title": "甲的子", "level": 2, "done": false },
                    { "id": "d", "title": "乙", "level": 1, "done": false }
                ]
            }
        ],
        "laneWidth": 360
    }));

    board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"a".to_string(),
        &"l2".to_string(),
        1,
    )
    .expect("移动应成功");

    assert_eq!(
        ids(&board.lanes[1].tasks),
        vec!["c", "c1", "a", "d"],
        "index=1 表示插到第 2 条一级任务之前，不是插到扁平列表第 2 行之前"
    );
}

/// 目标下标超出范围时追加到末尾，不会越界或丢弃任务。
#[test]
fn board_move_task_index_beyond_end_appends() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "一", "color": "#07C160",
              "tasks": [{ "id": "a", "title": "待移动", "level": 1, "done": false }] },
            { "id": "l2", "name": "二", "color": "#576B95",
              "tasks": [
                  { "id": "c", "title": "甲", "level": 1, "done": false },
                  { "id": "d", "title": "乙", "level": 1, "done": false }
              ] }
        ],
        "laneWidth": 360
    }));

    board_cmd::move_task_between_lanes(
        &mut board,
        &"l1".to_string(),
        &"a".to_string(),
        &"l2".to_string(),
        99,
    )
    .expect("移动应成功");

    assert_eq!(
        ids(&board.lanes[1].tasks),
        vec!["c", "d", "a"],
        "超界下标追加到末尾"
    );
    assert!(board.lanes[0].tasks.is_empty(), "源分组清空");
}

/// 看板分组 id 顺序。
fn ids_lanes(board: &BoardData) -> Vec<String> {
    board.lanes.iter().map(|lane| lane.id.clone()).collect()
}

/// 用单分组看板跑「删到最后一个分组」的领域层等价操作：直接移除后视图仍可序列化。
///
/// `lane_del`/`group_del` 命令层已无「至少保留一个」守卫，这里的断言对象是
/// 空看板经 `board_view` 拼装与 JSON 往返后仍是合法视图，界面拿到空分组列表。
#[test]
fn board_allows_deleting_the_last_lane_and_empty_board_roundtrips() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "唯一分组", "color": "#07C160", "tasks": [
                { "id": "a", "title": "写周报", "level": 1, "done": false }
            ] }
        ],
        "laneWidth": 360
    }));

    // 走命令层同款 helper（lane_del/group_del 内部就是它）：证明无「至少保留一个」守卫。
    let name = board_cmd::remove_lane_by_id(&mut board, &"l1".to_string());
    assert_eq!(name.as_deref(), Some("唯一分组"));
    assert!(board.lanes.is_empty(), "删掉唯一分组后看板为空");

    // 空看板仍能拼出合法视图并完成 JSON 往返（落盘/重读不丢结构）。
    let view = task_shared::board_view(&board);
    assert!(view.lanes.is_empty());
    assert_eq!((view.done, view.total), (0, 0));

    let value = serde_json::to_value(&board).expect("空看板应能序列化");
    let mut reparsed = board_of(&value);
    assert!(reparsed.lanes.is_empty());

    // 空看板上仍可重建分组（lane_create 路径的领域等价操作）。
    reparsed.lanes.push(task_shared::LaneData::empty(
        "l9".into(),
        "新分组",
        "#07C160",
    ));
    assert_eq!(ids_lanes(&reparsed), vec!["l9"]);
}

/// 快速输入回车添加任务后，切到 Markdown 视图时序列化文本必须包含新任务。
///
/// 对应前端「输入任务回车添加 → 转换成 Markdown 格式不丢内容」的修复：
/// `board_view` 每次都从任务树重新序列化 `md_text`，不依赖旧缓存。
#[test]
fn board_md_text_reflects_quickly_added_task() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "本周交付",
            "color": "#576B95",
            "mode": "card",
            "tasks": [
                { "id": "b", "title": "锁屏播放器白噪音", "level": 1, "done": false }
            ]
        }],
        "laneWidth": 360
    }));

    // lane_task_add 的领域等价操作：非空标题插到本组最前。
    board.lanes[0].tasks.insert(
        0,
        TaskItem::new("t-new".to_string(), "探针新增任务甲", 1, false),
    );

    let view = task_shared::board_view(&board);
    assert!(
        view.lanes[0].md_text.contains("探针新增任务甲"),
        "新任务必须在 md_text 里"
    );
    assert!(
        view.lanes[0].md_text.contains("锁屏播放器白噪音"),
        "原有任务不丢"
    );

    // 再写回 Markdown（切视图后用户编辑文本）：往返后任务仍在。
    board_cmd::apply_lane_markdown(&mut board.lanes[0], &view.lanes[0].md_text);
    let titles_after = board.lanes[0]
        .tasks
        .iter()
        .map(|item| item.title.clone())
        .collect::<Vec<_>>();
    assert!(titles_after.contains(&"探针新增任务甲".to_string()));
}

/// 空草稿保存应用空看板（分组管理删空后点「保存」的链路）。
#[test]
fn board_empty_group_draft_applies_empty_board() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "唯一分组", "color": "#07C160", "tasks": [] }
        ],
        "laneWidth": 360
    }));

    board_cmd::apply_group_draft(&mut board, &[]);
    assert!(board.lanes.is_empty(), "空草稿应清空看板");
    let view = task_shared::board_view(&board);
    assert!(view.lanes.is_empty());
    assert_eq!((view.done, view.total), (0, 0));
}

/// 组内拖动到任务行右侧：成为该行的子任务，追加到其子任务末尾。
///
/// 一级行上的「成为子任务」落点传 `level = 锚点层级 + 1`，这是把全一级清单
/// 建成两级、三级树的唯一拖动入口。
#[test]
fn board_reorder_task_creates_child_under_anchor() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "本周交付",
            "color": "#576B95",
            "tasks": [
                { "id": "a", "title": "甲", "level": 1, "done": false },
                { "id": "b", "title": "乙", "level": 1, "done": false },
                { "id": "c", "title": "丙", "level": 1, "done": false }
            ]
        }],
        "laneWidth": 360
    }));

    let outcome = board_cmd::reorder_task_in_lane(
        &mut board,
        &"l1".to_string(),
        &"c".to_string(),
        &"a".to_string(),
        false,
        2,
    )
    .expect("成为子任务应成功");
    assert!(
        matches!(outcome, board_cmd::MovedTask::Moved { .. }),
        "应报告已移动：{outcome:?}"
    );

    let lane = &board.lanes[0];
    assert_eq!(
        lane.tasks
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "c", "b"],
        "c 紧跟 a，b 留在根层"
    );
    assert_eq!(lane.tasks[1].level, 2, "c 成为二级");
}

/// 「隐藏已完成」是看板视图开关：JSON 往返保留，视图据此下发 `hideDone`，计数不变。
#[test]
fn board_hide_done_roundtrips_and_reports_in_view() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "本周交付",
            "color": "#576B95",
            "tasks": [
                { "id": "a", "title": "甲", "level": 1, "done": false },
                { "id": "b", "title": "乙", "level": 1, "done": true }
            ]
        }],
        "laneWidth": 360
    }));
    assert!(!board.hide_done, "缺字段时默认显示已完成");
    assert!(!task_shared::board_view(&board).hide_done);

    board.hide_done = true;
    let value = serde_json::to_value(&board).expect("看板应能序列化");
    let reparsed = board_of(&value);
    let view = task_shared::board_view(&reparsed);

    assert!(view.hide_done, "开关随存档往返");
    assert_eq!(
        (view.done, view.total),
        (1, 2),
        "隐藏只影响显示，计数含全部任务"
    );
}

/// 「标题只显示一行」是看板视图开关：JSON 往返保留，视图据此下发 `foldTitle`。
#[test]
fn board_fold_title_roundtrips_and_reports_in_view() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "本周交付",
            "color": "#576B95",
            "tasks": [{ "id": "a", "title": "甲", "level": 1, "done": false }]
        }],
        "laneWidth": 360
    }));
    assert!(!board.fold_title, "缺字段时默认不折叠标题");
    assert!(!task_shared::board_view(&board).fold_title);

    board.fold_title = true;
    let value = serde_json::to_value(&board).expect("看板应能序列化");
    let view = task_shared::board_view(&board_of(&value));

    assert!(view.fold_title, "开关随存档往返");
}

/// 拖拽重排共享规则：插到锚点前成为同级。
#[test]
fn reorder_to_anchor_places_beside_anchor() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "甲", "level": 1, "done": false },
        { "id": "b", "title": "乙", "level": 1, "done": false }
    ]));

    let outcome = task_shared::reorder_to_anchor(&mut items, &"b".into(), &"a".into(), true, 1)
        .expect("重排应成功");
    assert!(
        matches!(outcome, task_shared::ReorderOutcome::Moved { .. }),
        "应报告已移动：{outcome:?}"
    );
    assert_eq!(ids(&items), vec!["b", "a"], "b 插到 a 之前");
}

/// 拖拽重排共享规则：落到锚点行右侧区域成为子任务。
#[test]
fn reorder_to_anchor_becomes_child_of_anchor() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "甲", "level": 1, "done": false },
        { "id": "b", "title": "乙", "level": 1, "done": false }
    ]));

    task_shared::reorder_to_anchor(&mut items, &"b".into(), &"a".into(), false, 2)
        .expect("重排应成功");
    assert_eq!(ids(&items), vec!["a", "b"], "b 移到 a 之后");
    assert_eq!(items[1].level, 2, "b 成为 a 的二级子任务");
}

/// 拖拽重排共享规则：拖到自己子树内是无效落点，清单保持原样。
#[test]
fn reorder_to_anchor_into_own_subtree_is_missing() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "甲", "level": 1, "done": false },
        { "id": "b", "title": "乙", "level": 2, "done": false }
    ]));

    let outcome = task_shared::reorder_to_anchor(&mut items, &"a".into(), &"b".into(), false, 1)
        .expect("重排应成功");
    assert_eq!(
        outcome,
        task_shared::ReorderOutcome::Missing,
        "拖进自己子树应拒绝"
    );
    assert_eq!(ids(&items), vec!["a", "b"], "清单应保持原样");
}

/// 拖拽重排共享规则：层级超限（子树高度 + 目标层级 > 3）报错且不动清单。
#[test]
fn reorder_to_anchor_over_depth_limit_is_error() {
    // 两棵树：x 带二级子任务 y；a 带完整三级子树 b→c。把 a 放到 y 的同级（二级）
    // 会让子树整体下沉一层，总高 4 层，超出三级上限。
    let mut items = items_of(&json!([
        { "id": "x", "title": "甲", "level": 1, "done": false },
        { "id": "y", "title": "乙", "level": 2, "done": false },
        { "id": "a", "title": "丙", "level": 1, "done": false },
        { "id": "b", "title": "丁", "level": 2, "done": false },
        { "id": "c", "title": "戊", "level": 3, "done": false }
    ]));

    let err = task_shared::reorder_to_anchor(&mut items, &"a".into(), &"y".into(), true, 2)
        .expect_err("超限应报错");
    assert_eq!(err.code, "task-depth-limit", "错误码应是层级超限");
    assert_eq!(ids(&items), vec!["x", "y", "a", "b", "c"], "清单应保持原样");
}

/// 拖拽重排共享规则：落点与原位置相同视为无变化。
#[test]
fn reorder_to_anchor_same_place_is_unchanged() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "甲", "level": 1, "done": false },
        { "id": "b", "title": "乙", "level": 1, "done": false }
    ]));

    let outcome = task_shared::reorder_to_anchor(&mut items, &"a".into(), &"b".into(), true, 1)
        .expect("重排应成功");
    assert_eq!(
        outcome,
        task_shared::ReorderOutcome::Unchanged,
        "放回原位应报告无变化"
    );
}

/// 任务时间戳：创建时间只在缺失时补，完成时间随完成状态增删（对应需求「任务要有
/// 创建时间与完成时间」）。
#[test]
fn stamp_times_writes_created_and_completed_once() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "甲", "level": 1, "done": false },
        { "id": "b", "title": "乙", "level": 1, "done": true }
    ]));

    task_shared::stamp_times(&mut items, 1_700_000_000_000);
    assert_eq!(items[0].created_at(), Some(1_700_000_000_000));
    assert_eq!(items[0].completed_at(), None, "未完成任务没有完成时间");
    assert_eq!(items[1].created_at(), Some(1_700_000_000_000));
    assert_eq!(
        items[1].completed_at(),
        Some(1_700_000_000_000),
        "已完成任务补完成时间"
    );

    // 再次提交不改写已有创建时间；取消完成后清掉完成时间。
    items[1].done = false;
    task_shared::stamp_times(&mut items, 1_800_000_000_000);
    assert_eq!(
        items[1].created_at(),
        Some(1_700_000_000_000),
        "创建时间应保留首次写入的值"
    );
    assert_eq!(items[1].completed_at(), None, "取消完成应清掉完成时间");

    let view = task_shared::task_views(&items);
    assert_eq!(view[1].created_at, Some(1_700_000_000_000));
    assert_eq!(view[1].completed_at, None, "完成时间不进视图");
}
