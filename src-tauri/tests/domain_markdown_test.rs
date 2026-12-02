//! Markdown 互转（`domain::markdown`）的集成测试。
//!
//! 用例从模块内嵌单测原样迁出，测试逻辑与断言未改动，只把 `use super::*`
//! 换成对 `jianjie_desktop_assistant_lib::domain` 的显式引用。

use jianjie_desktop_assistant_lib::domain::markdown::{
    BOARD_TITLE, DEFAULT_LANE_NAME, parse_board_markdown, parse_markdown, to_board_markdown,
    to_board_markdown_with_done, to_markdown,
};
use jianjie_desktop_assistant_lib::domain::model::Id;
use jianjie_desktop_assistant_lib::domain::task_tree::{Lane, TaskLevel, TaskNode};

/// 依次生成 `i1`、`i2`……的 id 工厂。
fn ids() -> impl FnMut() -> Id {
    let mut next = 0;
    move || {
        next += 1;
        format!("i{next}")
    }
}

/// 把任务树拍平成「标题、深度、完成」序列，用于忽略 id 比较结构。
fn shape(tasks: &[TaskNode]) -> Vec<(String, u8, bool)> {
    fn walk(tasks: &[TaskNode], depth: u8, out: &mut Vec<(String, u8, bool)>) {
        for task in tasks {
            out.push((task.title.clone(), depth, task.done));
            walk(&task.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(tasks, 1, &mut out);
    out
}

/// 一条一级任务，带一个已完成二级与一个未完成三级。
fn template_tree() -> Vec<TaskNode> {
    parse_markdown(
        "- 收集素材\n  - [x] 写提纲\n    - 核对数据\n- 发布\n",
        ids(),
    )
}

#[test]
fn parse_builds_nested_tree_from_indentation() {
    let tree = template_tree();
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].children.len(), 1);
    assert_eq!(tree[0].children[0].title, "写提纲");
    assert_eq!(tree[0].children[0].level, TaskLevel::Second);
    assert_eq!(tree[0].children[0].children[0].level, TaskLevel::Third);
    assert!(tree[0].children[0].done);
}

#[test]
fn parse_accepts_star_tab_and_plain_dash_lines() {
    let tree = parse_markdown("\t* 一级\n  - 二级\n- [X] 完成\n", ids());
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].level, TaskLevel::First);
    assert_eq!(tree[0].children[0].level, TaskLevel::Second);
    assert!(tree[1].done);
}

#[test]
fn parse_ignores_non_task_lines_and_empty_titles() {
    let tree = parse_markdown("# 标题\n\n- \n- [ ]   \n说明文字\n- 真任务\n", ids());
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].title, "真任务");
}

#[test]
fn parse_clamps_deeper_than_three_levels() {
    let tree = parse_markdown("- 一级\n  - 二级\n          - 超深\n", ids());
    let third = &tree[0].children[0].children[0];
    assert_eq!(third.title, "超深");
    assert_eq!(third.level, TaskLevel::Third);
}

#[test]
fn template_dialect_round_trip_is_lossless() {
    let tree = template_tree();
    let text = to_markdown(&tree);
    assert_eq!(
        text,
        "- [ ] 收集素材\n  - [x] 写提纲\n    - [ ] 核对数据\n- [ ] 发布"
    );
    let reparsed = parse_markdown(&text, ids());
    assert_eq!(shape(&tree), shape(&reparsed));
}

#[test]
fn today_dialect_round_trip_is_lossless() {
    // 今日清单与模板共用同一份正文方言，未写勾选框即未完成。
    let tree = parse_markdown("- 写周报\n- [x] 整理桌面\n  - 回收站\n", ids());
    let reparsed = parse_markdown(&to_markdown(&tree), ids());
    assert_eq!(shape(&tree), shape(&reparsed));
    assert_eq!(reparsed[0].children.len(), 0);
    assert_eq!(reparsed[1].children[0].title, "回收站");
}

#[test]
fn empty_list_serializes_to_empty_text() {
    assert_eq!(to_markdown(&[]), "");
    assert!(parse_markdown("", ids()).is_empty());
}

#[test]
fn board_dialect_splits_lanes_and_defaults_unheaded_tasks() {
    let text =
        "- 先出现\n## 工作\n- [x] 写周报\n  - 收集数据\n# 计划任务\n## 生活\n- 买菜\n## 空分组\n";
    let lanes = parse_board_markdown(text, ids());
    assert_eq!(lanes.len(), 3);
    assert_eq!(lanes[0].name, DEFAULT_LANE_NAME);
    assert_eq!(lanes[0].tasks.len(), 1);
    assert_eq!(lanes[1].name, "工作");
    assert_eq!(lanes[1].tasks[0].children[0].title, "收集数据");
    assert_eq!(lanes[2].name, "生活");
    assert!(!lanes[2].tasks[0].done);
}

#[test]
fn board_dialect_round_trip_is_lossless() {
    let lanes = parse_board_markdown(
        "## 工作\n- [x] 写周报\n  - 收集数据\n## 生活\n- 买菜\n",
        ids(),
    );
    let text = to_board_markdown(&lanes);
    assert!(text.starts_with("# 计划任务"));
    let reparsed = parse_board_markdown(&text, ids());
    assert_eq!(reparsed.len(), lanes.len());
    for (before, after) in lanes.iter().zip(&reparsed) {
        assert_eq!(before.name, after.name);
        assert_eq!(shape(&before.tasks), shape(&after.tasks));
    }
}

#[test]
fn empty_board_still_has_title() {
    assert_eq!(to_board_markdown(&[]), BOARD_TITLE);
    assert!(parse_board_markdown(BOARD_TITLE, ids()).is_empty());
}

#[test]
fn board_export_can_omit_completed_tasks() {
    let lanes = parse_board_markdown(
        "## 工作\n- [x] 已完成父任务\n  - 已完成子任务\n- 未完成任务\n",
        ids(),
    );
    let text = to_board_markdown_with_done(&lanes, false);
    assert!(text.contains("- [ ] 未完成任务"));
    assert!(!text.contains("已完成父任务"));
    assert!(!text.contains("已完成子任务"));

    let nested = vec![Lane {
        id: "lane".into(),
        name: "工作".into(),
        color: "#07C160".into(),
        folded: false,
        tasks: vec![TaskNode {
            id: "parent".into(),
            title: "未完成父任务".into(),
            done: false,
            level: TaskLevel::First,
            children: vec![TaskNode {
                id: "child".into(),
                title: "已完成子任务".into(),
                done: true,
                level: TaskLevel::Second,
                children: Vec::new(),
            }],
        }],
    }];
    let text = to_board_markdown_with_done(&nested, false);
    assert!(text.contains("- [ ] 未完成父任务"));
    assert!(!text.contains("已完成子任务"));
}
