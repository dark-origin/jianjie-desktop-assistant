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

// ---------- 类别（R09-21 ~ R09-27） ----------

use jianjie_desktop_assistant_lib::domain::task_tree::{
    Category, ERR_CATEGORY_LIMIT, ERR_LANE_COLOR_INVALID, MAX_CATEGORIES, MAX_CATEGORY_NAME,
    UNCATEGORIZED_ID, category_assigned, ensure_category_capacity, normalize_category_name,
};

/// 造一个类别，测试里不关心配色轮换。
fn category(id: &str, name: &str) -> Category {
    Category {
        id: id.to_string(),
        name: name.to_string(),
        color: "#576B95".to_string(),
        folded: false,
    }
}

/// R09-22：类别名空串报错、超长截断到 24 字。
#[test]
fn rule_r09_22_category_name_limits() {
    assert!(normalize_category_name("   ").is_err());
    let long = "甲".repeat(MAX_CATEGORY_NAME + 5);
    let name = normalize_category_name(&long).expect("合法名称应通过");
    assert_eq!(name.chars().count(), MAX_CATEGORY_NAME);
}

/// R09-22：类别数量上限，第 21 个被拒。
#[test]
fn rule_r09_22_category_capacity_limit() {
    ensure_category_capacity(MAX_CATEGORIES - 1).expect("未到上限应放行");
    let err = ensure_category_capacity(MAX_CATEGORIES).unwrap_err();
    assert_eq!(err.code, ERR_CATEGORY_LIMIT);
}

/// R09-21：归属校验——指向存在的类别才算有效，未分类与悬空 id 都无效。
#[test]
fn rule_r09_21_assignment_validity() {
    let categories = vec![category("c1", "工作")];
    assert!(category_assigned(&categories, &Some("c1".to_string())));
    assert!(!category_assigned(&categories, &Some("ghost".to_string())));
    assert!(!category_assigned(&categories, &None));
}

/// R09-21：一个分组恰有一条归属；assign_lane 覆盖旧归属，悬空类别按未分类处理。
#[test]
fn rule_r09_21_assign_lane_single_owner() {
    let mut board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "今日重点", "color": "#07C160", "tasks": [] }
        ],
        "laneWidth": 360,
        "categories": [
            { "id": "c1", "name": "工作", "color": "#576B95" }
        ],
        "assignments": [ { "laneId": "l1", "categoryId": null } ]
    }))
    .expect("看板 JSON 应能解析");
    assert_eq!(board.category_of_lane(&"l1".to_string()), None);
    board.assign_lane(&"l1".to_string(), Some("ghost".to_string()));
    // 指向不存在的类别：按未分类处理。
    assert_eq!(board.category_of_lane(&"l1".to_string()), None);
    board.assign_lane(&"l1".to_string(), Some("c1".to_string()));
    assert_eq!(
        board.category_of_lane(&"l1".to_string()),
        Some(&"c1".to_string())
    );
    // 一条分组至多一条归属记录。
    assert_eq!(board.assignments.len(), 1);
}

/// R09-23：删除类别不删分组，其下分组回落未分类。
#[test]
fn rule_r09_23_category_del_no_cascade() {
    let mut board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "今日重点", "color": "#07C160", "tasks": [
                { "id": "i1", "title": "任务", "level": 1, "done": false }
            ] },
            { "id": "l2", "name": "稍后", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360,
        "categories": [ { "id": "c1", "name": "工作", "color": "#576B95" } ],
        "assignments": [ { "laneId": "l1", "categoryId": "c1" } ]
    }))
    .expect("看板 JSON 应能解析");
    board.categories.retain(|c| c.id != "c1");
    board.tidy_assignments();
    assert_eq!(board.lanes.len(), 2, "分组不应被级联删除");
    assert_eq!(board.lanes[0].tasks.len(), 1, "任务不应被级联删除");
    assert_eq!(
        board.category_of_lane(&"l1".to_string()),
        None,
        "应回落未分类"
    );
}

/// R09-24：类别视图按类别汇总完成数，未分类行只在有未归属分组时出现。
#[test]
fn rule_r09_24_category_view_stats() {
    let board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "工作", "color": "#07C160", "tasks": [
                { "id": "i1", "title": "甲", "level": 1, "done": true },
                { "id": "i2", "title": "乙", "level": 1, "done": false }
            ] },
            { "id": "l2", "name": "零散", "color": "#576B95", "tasks": [
                { "id": "i3", "title": "丙", "level": 1, "done": true }
            ] }
        ],
        "laneWidth": 360,
        "categories": [ { "id": "c1", "name": "工作", "color": "#576B95" } ],
        "assignments": [ { "laneId": "l1", "categoryId": "c1" } ]
    }))
    .expect("看板 JSON 应能解析");
    let view = task_shared::board_view(&board);
    assert_eq!(view.categories.len(), 2, "工作 + 未分类");
    let work = view
        .categories
        .iter()
        .find(|c| c.id == "c1")
        .expect("应有工作类别");
    assert_eq!((work.done, work.total, work.lane_ids.len()), (1, 2, 1));
    let loose = view
        .categories
        .iter()
        .find(|c| c.id == UNCATEGORIZED_ID)
        .expect("未归属分组应出未分类行");
    assert_eq!((loose.done, loose.total), (1, 1));
}

/// R09-27：导出写类别标题，导入按 `#` 重建类别与归属；旧格式归未分类。
#[test]
fn rule_r09_27_markdown_roundtrip_with_categories() {
    let mut board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "重点", "color": "#07C160", "tasks": [
                { "id": "i1", "title": "甲", "level": 1, "done": false }
            ] },
            { "id": "l2", "name": "零散", "color": "#576B95", "tasks": [
                { "id": "i2", "title": "乙", "level": 1, "done": false }
            ] }
        ],
        "laneWidth": 360,
        "categories": [ { "id": "c1", "name": "工作", "color": "#576B95" } ],
        "assignments": [ { "laneId": "l1", "categoryId": "c1" } ]
    }))
    .expect("看板 JSON 应能解析");
    // 覆盖导入带类别标题的文本。
    let text = "# 计划任务\n\n# 工作\n\n## 重点\n- [ ] 甲\n\n## 零散\n- [ ] 乙\n";
    let made = board_cmd::import_board(&mut board, text, false);
    let (_, tasks) = made.expect("有效内容应能导入");
    assert_eq!(tasks, 2);
    assert_eq!(board.categories.len(), 1);
    assert_eq!(board.categories[0].name, "工作");
    assert_eq!(board.lanes.len(), 2);
    // 两个分组都归入同一个类别。
    assert!(
        board
            .lanes
            .iter()
            .all(|lane| board.category_of_lane(&lane.id) == Some(&board.categories[0].id))
    );
    // 旧格式（无 # 类别标题）导入后全归未分类。
    let plain = "# 计划任务\n\n## 旧格式\n- [ ] 丙\n";
    let made = board_cmd::import_board(&mut board, plain, false);
    assert!(made.is_some());
    assert!(board.categories.is_empty(), "覆盖导入无类别标题应清空类别");
    assert!(
        board
            .lanes
            .iter()
            .all(|lane| board.category_of_lane(&lane.id).is_none())
    );
}

/// R09-22：草稿行配色必须六选一（复用分组配色校验）。
#[test]
fn rule_r09_22_category_color_validation() {
    let err = jianjie_desktop_assistant_lib::domain::task_tree::validate_lane_color("#123456")
        .unwrap_err();
    assert_eq!(err.code, ERR_LANE_COLOR_INVALID);
}

/// R09-26：lane_categorize 的空类别 id 等价于未分类。
#[test]
fn rule_r09_26_categorize_empty_is_uncategorized() {
    let mut board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "重点", "color": "#07C160", "tasks": [] }
        ],
        "laneWidth": 360,
        "categories": [ { "id": "c1", "name": "工作", "color": "#576B95" } ],
        "assignments": [ { "laneId": "l1", "categoryId": "c1" } ]
    }))
    .expect("看板 JSON 应能解析");
    board.assign_lane(&"l1".to_string(), None);
    assert_eq!(board.category_of_lane(&"l1".to_string()), None);
}

/// R09-24：分类侧栏的数量是分组数，不是任务总数。
#[test]
fn rule_r09_24_category_count_is_lane_count() {
    let board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "重点", "color": "#07C160", "tasks": [
                { "id": "a", "title": "任务一", "level": 1, "done": false },
                { "id": "b", "title": "任务二", "level": 1, "done": true }
            ] },
            { "id": "l2", "name": "稍后", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360,
        "categories": [ { "id": "c1", "name": "工作", "color": "#576B95" } ],
        "assignments": [
            { "laneId": "l1", "categoryId": "c1" },
            { "laneId": "l2", "categoryId": "c1" }
        ]
    }))
    .expect("看板 JSON 应能解析");

    let view = task_shared::board_view(&board);
    let category = view
        .categories
        .iter()
        .find(|item| item.id == "c1")
        .expect("工作分类应出现在视图里");
    assert_eq!(category.lane_count, 2, "两个分组都归到工作分类");
    assert_eq!(category.total, 2, "任务总数仍是 2");
}

/// R09-15：任务标题里的换行与 Markdown 标记会被识别并清理。
#[test]
fn rule_r09_15_task_title_inspection_flags_and_cleans() {
    let clean = task_tree::inspect_task_title("整理需求清单");
    assert!(!clean.has_issue, "普通标题不应报问题");
    assert_eq!(clean.cleaned, "整理需求清单");

    let broken = task_tree::inspect_task_title("第一行\n第二行");
    assert!(broken.has_issue, "换行符必须被识别");
    assert_eq!(broken.cleaned, "第一行 第二行");
    assert!(!broken.message.is_empty(), "有问题时要有提示文案");

    let heading = task_tree::inspect_task_title("- [ ] 伪任务");
    assert!(heading.has_issue, "行首任务标记必须被识别");
    assert_eq!(heading.cleaned, "伪任务");

    let tabs = task_tree::inspect_task_title("带\t制表符");
    assert!(tabs.has_issue);
    assert_eq!(tabs.cleaned, "带 制表符");
}

/// R09-24：没有归属的分组在「未分类」行里也按分组数统计。
#[test]
fn rule_r09_24_uncategorized_lane_count() {
    let board = task_shared::parse_board(&json!({
        "lanes": [
            { "id": "l1", "name": "重点", "color": "#07C160", "tasks": [] },
            { "id": "l2", "name": "稍后", "color": "#576B95", "tasks": [] }
        ],
        "laneWidth": 360
    }))
    .expect("看板 JSON 应能解析");

    let view = task_shared::board_view(&board);
    let uncategorized = view
        .categories
        .iter()
        .find(|item| item.id == task_tree::UNCATEGORIZED_ID)
        .expect("有未归属分组时应有未分类行");
    assert_eq!(uncategorized.lane_count, 2);
}
