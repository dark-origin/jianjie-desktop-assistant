//! 模板、看板与今日清单命令层的集成测试。
//!
//! 用例走完整链路：共享域 JSON → 反序列化 → 领域规则 → 序列化回 JSON，
//! 覆盖勾选连带、完成排序、删除级联与三级上限反例。

use serde_json::{json, Value};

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

    assert_eq!(ids(&items), vec!["b", "a", "a1", "a2"], "完成的分支排到末尾");
    assert!(!items[0].done);
    assert!(items[1..].iter().all(|item| item.done), "父任务连带子任务一起完成");

    let value = value_of(&items);
    let view = task_shared::today_view_at(&items_of(&value), false, 1_764_000_000_000);
    assert_eq!((view.done, view.total), (3, 4));
    assert!(view.date_text.contains(" 月 ") && view.date_text.contains(" · 周"));
    let stats = view.items[1].children.as_ref().expect("父任务应有子任务统计");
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
    assert_eq!(items.iter().map(|item| item.level).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert!(items[1].done);

    let reparsed = items_of(&value_of(&items));
    assert_eq!(task_shared::markdown_of(&reparsed), "- [ ] 一级\n  - [x] 二级\n    - [ ] 三级");
}

#[test]
fn today_add_child_stops_at_third_level() {
    let mut items = items_of(&json!([
        { "id": "a", "title": "一级", "level": 1, "done": false },
        { "id": "a1", "title": "二级", "level": 2, "done": false },
        { "id": "a2", "title": "三级", "level": 3, "done": false }
    ]));

    today_cmd::op_add_child(&mut items, &"a".to_string()).expect("二级任务还能加子任务");
    assert_eq!(items.iter().map(|item| item.level).collect::<Vec<_>>(), vec![1, 2, 3, 2]);

    let err = today_cmd::op_add_child(&mut items, &"a2".to_string()).expect_err("三级任务不能再加子任务");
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
    let made = captured.iter().find(|item| item.id == id).expect("新模板应存在");
    assert_eq!(made.name, "今日清单 2 条");
    assert!(made.items.iter().all(|item| !item.done), "生成模板不复制完成状态");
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
            "row": 0,
            "folded": false,
            "mode": "card",
            "tasks": [
                { "id": "a", "title": "写周报", "level": 1, "done": false },
                { "id": "a1", "title": "收集数据", "level": 2, "done": false },
                { "id": "b", "title": "整理桌面", "level": 1, "done": false }
            ]
        }],
        "lines": 2,
        "laneWidth": 360
    }));

    board_cmd::toggle_lane_task(&mut board.lanes[0], &"a".to_string()).expect("勾选应成功");
    board_cmd::add_lane_task_child(&mut board.lanes[0], &"b".to_string()).expect("二级子任务应成功");

    let value = serde_json::to_value(&board).expect("看板应能序列化");
    let reparsed = board_of(&value);
    let tasks = &reparsed.lanes[0].tasks;
    assert_eq!(titles(tasks), vec!["整理桌面", "新子任务", "写周报", "收集数据"]);
    assert!(tasks[2..].iter().all(|item| item.done));
    assert!(tasks[..2].iter().all(|item| !item.done));
    assert_eq!(tasks[1].level, 2);

    let view = task_shared::board_view(&reparsed);
    assert_eq!((view.done, view.total), (2, 4));
    assert!(view.lanes[0].md_text.starts_with("- [ ] 整理桌面"));
}

#[test]
fn board_task_depth_stops_at_third_level_and_import_roundtrips() {
    let mut board = board_of(&json!({
        "lanes": [{
            "id": "l1",
            "name": "深度",
            "color": "#576B95",
            "row": 0,
            "folded": false,
            "mode": "md",
            "tasks": [
                { "id": "a", "title": "一级", "level": 1, "done": false },
                { "id": "a1", "title": "二级", "level": 2, "done": false },
                { "id": "a2", "title": "三级", "level": 3, "done": false }
            ]
        }],
        "lines": 2,
        "laneWidth": 360
    }));
    let err = board_cmd::add_lane_task_child(&mut board.lanes[0], &"a2".to_string())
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
fn board_rows_distribute_and_move_between_rows() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "一", "color": "#07C160", "row": 0, "tasks": [] },
            { "id": "l2", "name": "二", "color": "#576B95", "row": 0, "tasks": [] },
            { "id": "l3", "name": "三", "color": "#A56A00", "row": 0, "tasks": [] },
            { "id": "l4", "name": "四", "color": "#6B6B6B", "row": 0, "tasks": [] }
        ],
        "lines": 3,
        "laneWidth": 360
    }));

    board_cmd::even_distribute(&mut board);
    assert_eq!(board.lanes.iter().map(|lane| lane.row).collect::<Vec<_>>(), vec![0, 0, 1, 2]);

    assert!(board_cmd::move_lane(&mut board, &"l1".to_string(), 2.0, 0.0));
    assert_eq!(ids_lanes(&board), vec!["l2", "l3", "l1", "l4"]);
    assert_eq!(board.lanes[2].row, 2);

    board.lines = 2;
    board_cmd::even_distribute(&mut board);
    assert_eq!(board.lanes.iter().map(|lane| lane.row).collect::<Vec<_>>(), vec![0, 0, 1, 1]);
}

#[test]
fn board_group_draft_applies_names_colors_and_order() {
    let mut board = board_of(&json!({
        "lanes": [
            { "id": "l1", "name": "旧名", "color": "#07C160", "row": 0, "tasks": [] },
            { "id": "l2", "name": "保留", "color": "#576B95", "row": 0, "tasks": [] }
        ],
        "lines": 2,
        "laneWidth": 360
    }));
    let draft = vec![
        task_shared::GroupRow { id: "l2".into(), name: "改名".into(), color: "#C0392B".into() },
        task_shared::GroupRow { id: "g9".into(), name: "   ".into(), color: "#7B5EA7".into() },
    ];

    board_cmd::apply_group_draft(&mut board, &draft);
    assert_eq!(ids_lanes(&board), vec!["l2", "g9"]);
    assert_eq!(board.lanes[0].name, "改名");
    assert_eq!(board.lanes[0].color, "#C0392B");
    assert_eq!(board.lanes[1].name, "未命名分组", "空名称保存后变成未命名分组");
}

/// 看板分组 id 顺序。
fn ids_lanes(board: &BoardData) -> Vec<String> {
    board.lanes.iter().map(|lane| lane.id.clone()).collect()
}
