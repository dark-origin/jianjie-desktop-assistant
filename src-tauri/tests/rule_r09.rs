//! 需求 09 中尚未被现有测试覆盖的看板规则：旧行数字段兼容、宽度上限、快速输入
//! 插到最前、Markdown 追加导入、第三级再按 Tab 的反例与父任务进度只算直接子任务。

use serde_json::json;

use jianjie_desktop_assistant_lib::app::commands::board_cmd;
use jianjie_desktop_assistant_lib::app::commands::task_shared::{
    self, BoardData, DEFAULT_LANE_WIDTH, MAX_LANE_WIDTH, MIN_LANE_WIDTH, TaskItem,
};
use jianjie_desktop_assistant_lib::domain::task_tree::{
    self, ERR_TASK_DEPTH_LIMIT, TaskLevel, TaskNode, add_child, find_task, indent_task,
};

/// 造一条任务，测试里不关心 id 规律。
fn task(id: &str, title: &str, level: TaskLevel) -> TaskNode {
    TaskNode {
        id: id.to_string(),
        title: title.to_string(),
        done: false,
        level,
        children: Vec::new(),
    }
}

/// 一份含两个空分组的看板。
fn board() -> BoardData {
    task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "今日重点", "color": "#07C160", "tasks": [] },
            { "id": "l2", "name": "稍后", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360
    }))
    .expect("看板 JSON 应能解析")
}

/// R09-03：分组固定单行，旧存档里的 `lines` 与分组 `row` 读取时被忽略。
#[test]
fn rule_r09_03_legacy_lines_and_row_are_ignored() {
    let mut board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "今日重点", "color": "#07C160", "row": 2, "tasks": [] },
            { "id": "l2", "name": "稍后", "color": "#576B95", "tasks": [] }
        ],
        "lines": 3,
        "laneWidth": 360
    }))
    .expect("旧存档多出的行数字段应被忽略");

    assert_eq!(board.lanes.len(), 2, "旧字段不改变分组数量");
    assert!(
        board_cmd::move_lane(&mut board, &"l1".to_string(), 1.0),
        "单行里仍能按位置换序"
    );
    assert_eq!(
        board
            .lanes
            .iter()
            .map(|lane| lane.id.clone())
            .collect::<Vec<_>>(),
        vec!["l2", "l1"]
    );

    let value = serde_json::to_value(&board).expect("看板应能序列化");
    assert!(value.get("lines").is_none(), "写回时不再输出 lines");
    assert!(
        value["lanes"][0].get("row").is_none(),
        "写回时不再输出分组行号"
    );
}

/// R09-05：所有分组共用宽度，范围 240–600，默认 360。
#[test]
fn rule_r09_05_width_limits() {
    assert_eq!(DEFAULT_LANE_WIDTH, 360, "默认宽度 360 像素");
    assert_eq!(MIN_LANE_WIDTH, 240, "宽度下限 240 像素");
    assert_eq!(MAX_LANE_WIDTH, 600, "宽度上限 600 像素");

    let mut board = board();
    board.lane_width = 450;
    assert_eq!(board.lane_width, 450, "450 是合法宽度");
    assert!(
        (MIN_LANE_WIDTH..=MAX_LANE_WIDTH).contains(&board.lane_width),
        "宽度应落在 240–600"
    );
}

/// R09-12：快速输入把任务插到本组最前面，空格不会新增。
#[test]
fn rule_r09_12_quick_add_to_top() {
    let mut tasks = vec![
        task("t1", "写周报", TaskLevel::First),
        task("t2", "整理桌面", TaskLevel::First),
    ];
    task_tree::add_task_to_top(&mut tasks, "t0".to_string(), "整理会议纪要").unwrap();
    assert_eq!(tasks[0].id, "t0", "新任务应成为第一条");
    assert_eq!(tasks[0].title, "整理会议纪要");
    assert_eq!(tasks[0].level, TaskLevel::First, "快速输入添加一级任务");

    let error = task_tree::add_task_to_top(&mut tasks, "t9".to_string(), "   ").unwrap_err();
    assert_eq!(error.code, "task-title-empty", "空内容不新增");
    assert_eq!(tasks.len(), 3, "空内容被拒绝后清单长度不变");
}

/// R09-18：追加导入接在原分组之后，不改动已有分组。
#[test]
fn rule_r09_18_import_append_keeps_existing() {
    let mut board = board();
    let made = board_cmd::import_board(&mut board, "## 学习\n- [x] 读一章书\n  - 整理笔记\n", true)
        .expect("有效文本应能导入");
    assert_eq!(made, (1, 2), "追加应返回 1 个分组 2 个任务");
    assert_eq!(board.lanes.len(), 3, "原有两个分组保留");
    assert_eq!(board.lanes[0].id, "l1", "原有分组顺序不变");
    assert_eq!(board.lanes[2].name, "学习", "新分组接在最后");
    assert!(board.lanes[2].tasks[0].done, "完成标记应随导入保留");

    assert!(
        board_cmd::import_board(&mut board, "", true).is_none(),
        "空文本不导入"
    );
    assert_eq!(board.lanes.len(), 3, "空文本导入后分组数不变");
}

/// B-04：第三级任务再按 Tab 不产生第四级。
#[test]
fn rule_r09_14_third_level_tab_rejected() {
    let mut parent = task("p", "一级", TaskLevel::First);
    let mut second = task("p1", "二级", TaskLevel::Second);
    second
        .children
        .push(task("p11", "三级甲", TaskLevel::Third));
    second
        .children
        .push(task("p12", "三级乙", TaskLevel::Third));
    parent.children.push(second);
    let mut tasks = vec![parent];

    let error = indent_task(&mut tasks, &"p12".to_string()).unwrap_err();
    assert_eq!(error.code, ERR_TASK_DEPTH_LIMIT, "第四级应被拒绝");
    let deepest = find_task(&tasks, &"p11".to_string()).expect("三级任务应仍在");
    assert_eq!(deepest.level, TaskLevel::Third, "已有三级任务层级不变");
    let second = find_task(&tasks, &"p1".to_string()).expect("二级任务应仍在");
    assert_eq!(second.children.len(), 2, "被拒绝时子任务数量不变");
}

/// R09-11：父任务进度只算直接子任务，遇到同级或更高级任务就停。
#[test]
fn rule_r09_11_parent_progress_direct_children_only() {
    let mut parent = task("p", "父任务", TaskLevel::First);
    let mut done_child = task("p1", "子一", TaskLevel::Second);
    done_child.done = true;
    done_child
        .children
        .push(task("p11", "孙一", TaskLevel::Third));
    parent.children.push(done_child);
    parent.children.push(task("p2", "子二", TaskLevel::Second));
    let mut tasks = vec![parent, task("q", "另一个父任务", TaskLevel::First)];

    let stats = task_tree::stats_for(&tasks, &"p".to_string()).expect("父任务应有统计");
    assert_eq!((stats.done, stats.total), (1, 2), "只统计两条直接子任务");

    add_child(&mut tasks, &"p1".to_string(), "p12".to_string(), "孙二").unwrap();
    let stats = task_tree::stats_for(&tasks, &"p".to_string()).expect("父任务应有统计");
    assert_eq!((stats.done, stats.total), (1, 2), "孙任务不计入父任务进度");

    let flat: Vec<TaskItem> = vec![
        TaskItem::new("a".to_string(), "父", 1, false),
        TaskItem::new("a1".to_string(), "子", 2, false),
        TaskItem::new("a11".to_string(), "孙", 3, true),
        TaskItem::new("b".to_string(), "另一个父", 1, false),
    ];
    let stats = task_shared::stats_at(&flat, 0).expect("扁平扫描应得到父任务统计");
    assert_eq!(
        (stats.done, stats.total),
        (0, 1),
        "扁平扫描同样只算直接子任务"
    );
}
