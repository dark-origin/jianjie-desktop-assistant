//! 任务树域规则（`domain::task_tree`）的集成测试。
//!
//! 用例从模块内嵌单测原样迁出，测试逻辑与断言未改动，只把 `use super::*`
//! 换成对 `jianjie_desktop_assistant_lib::domain` 的显式引用。

use jianjie_desktop_assistant_lib::domain::task_tree::{
    ERR_LANE_COLOR_INVALID, ERR_LANE_NAME_EMPTY, ERR_TASK_DEPTH_LIMIT, ERR_TASK_LEVEL_MIN,
    ERR_TASK_NO_PREVIOUS, ERR_TASK_NOT_FOUND, ERR_TASK_TITLE_EMPTY, LANE_COLORS, Lane,
    MAX_LANE_NAME_CHARS, MAX_QUICK_TITLE_CHARS, TaskLevel, TaskNode, add_child, add_task,
    descendant_count, done_count, find_task, indent_task, normalize_lane_name,
    normalize_quick_title, outdent_task, place_as_root, place_beside, remove_task, rename_task,
    set_done, set_level, stats_for, sync_levels, take_subtree, toggle_task, total_count,
    validate_lane_color,
};

/// 造一条任务，测试里不关心 id 规律。
fn task(id: &str, title: &str, level: TaskLevel, done: bool) -> TaskNode {
    TaskNode {
        id: id.to_string(),
        title: title.to_string(),
        done,
        level,
        children: Vec::new(),
    }
}

/// 一级任务带两个二级子任务。
fn sample() -> Vec<TaskNode> {
    let mut parent = task("a", "写周报", TaskLevel::First, false);
    parent
        .children
        .push(task("a1", "收集数据", TaskLevel::Second, false));
    parent
        .children
        .push(task("a2", "写结论", TaskLevel::Second, false));
    vec![parent, task("b", "整理桌面", TaskLevel::First, false)]
}

/// 按 id 取任务；完成排序会移动位置，测试不能依赖下标。
fn node<'a>(tasks: &'a [TaskNode], id: &str) -> &'a TaskNode {
    find_task(tasks, &id.to_string()).expect("任务应存在")
}

#[test]
fn toggle_parent_checks_all_children() {
    let mut tree = sample();
    assert!(toggle_task(&mut tree, &"a".to_string()));
    let parent = node(&tree, "a");
    assert!(parent.done);
    assert!(parent.children.iter().all(|child| child.done));
}

#[test]
fn toggle_all_children_checks_parent() {
    let mut tree = sample();
    assert!(toggle_task(&mut tree, &"a1".to_string()));
    assert!(node(&tree, "a1").done);
    assert!(!node(&tree, "a").done, "只勾一个子任务时父任务不能跟着完成");
    assert!(toggle_task(&mut tree, &"a2".to_string()));
    assert!(node(&tree, "a").done, "子任务全部完成后父任务自动完成");
}

#[test]
fn uncheck_one_child_unchecks_parent() {
    let mut tree = sample();
    toggle_task(&mut tree, &"a".to_string());
    assert!(node(&tree, "a").done);
    assert!(toggle_task(&mut tree, &"a1".to_string()));
    assert!(!node(&tree, "a1").done);
    assert!(!node(&tree, "a").done, "有子任务未完成时父任务要取消完成");
}

#[test]
fn completed_tasks_move_after_incomplete_siblings() {
    let mut tree = sample();
    toggle_task(&mut tree, &"a".to_string());
    assert_eq!(tree[0].id, "b");
    assert_eq!(tree[1].id, "a");
    // 取消完成后不再搬回去：排序只把完成项放到后面，未完成项之间保持原顺序。
    toggle_task(&mut tree, &"a".to_string());
    assert_eq!(tree[0].id, "b");
    assert_eq!(tree[1].id, "a");
    assert!(!node(&tree, "a").done);
}

#[test]
fn set_done_checks_subtree_and_is_idempotent() {
    let mut tree = sample();
    assert!(set_done(&mut tree, &"a".to_string(), true));
    let parent = node(&tree, "a");
    assert!(parent.done && parent.children.iter().all(|child| child.done));
    assert!(set_done(&mut tree, &"a".to_string(), true));
    assert!(!set_done(&mut tree, &"missing".to_string(), true));
}

#[test]
fn add_child_under_second_level_reaches_third() {
    let mut tree = sample();
    let level = add_child(&mut tree, &"a".to_string(), "a3".to_string(), "新子任务").unwrap();
    assert_eq!(level, TaskLevel::Second);
    let parent = node(&tree, "a");
    assert_eq!(parent.children.len(), 3);
    assert_eq!(parent.children[2].title, "新子任务");
}

#[test]
fn add_child_under_third_level_is_rejected() {
    let mut tree = sample();
    add_child(&mut tree, &"a1".to_string(), "a11".to_string(), "三级").unwrap();
    let error = add_child(&mut tree, &"a11".to_string(), "a111".to_string(), "四级").unwrap_err();
    assert_eq!(error.code, ERR_TASK_DEPTH_LIMIT);
    assert!(error.message.contains("3 级"));
}

#[test]
fn add_task_rejects_empty_title() {
    let mut tree = Vec::new();
    let error = add_task(&mut tree, "n1".to_string(), "   ").unwrap_err();
    assert_eq!(error.code, ERR_TASK_TITLE_EMPTY);
    assert!(tree.is_empty());
}

#[test]
fn quick_title_is_capped_at_80_chars() {
    let long = "字".repeat(MAX_QUICK_TITLE_CHARS + 5);
    let title = normalize_quick_title(&long).unwrap();
    assert_eq!(title.chars().count(), MAX_QUICK_TITLE_CHARS);
    let error = normalize_quick_title("  ").unwrap_err();
    assert_eq!(error.code, ERR_TASK_TITLE_EMPTY);
}

#[test]
fn lane_name_is_capped_at_24_chars() {
    let long = "组".repeat(MAX_LANE_NAME_CHARS + 3);
    assert_eq!(
        normalize_lane_name(&long).unwrap().chars().count(),
        MAX_LANE_NAME_CHARS
    );
    assert_eq!(
        normalize_lane_name(" ").unwrap_err().code,
        ERR_LANE_NAME_EMPTY
    );
}

#[test]
fn lane_color_must_be_one_of_six() {
    assert!(validate_lane_color(LANE_COLORS[3]).is_ok());
    assert_eq!(
        validate_lane_color("#000000").unwrap_err().code,
        ERR_LANE_COLOR_INVALID
    );
}

#[test]
fn remove_task_cascades_to_children() {
    let mut tree = sample();
    assert!(remove_task(&mut tree, &"a".to_string()));
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].id, "b");
    assert!(!remove_task(&mut tree, &"a".to_string()));
}

#[test]
fn remove_last_unfinished_child_marks_parent_done() {
    let mut tree = sample();
    toggle_task(&mut tree, &"a1".to_string());
    assert!(!node(&tree, "a").done);
    remove_task(&mut tree, &"a2".to_string());
    assert!(
        node(&tree, "a").done,
        "剩下唯一的子任务已完成时父任务自动完成"
    );
}

#[test]
fn rename_task_rejects_empty_title() {
    let mut tree = sample();
    assert_eq!(
        rename_task(&mut tree, &"a".to_string(), "  ")
            .unwrap_err()
            .code,
        ERR_TASK_TITLE_EMPTY
    );
    rename_task(&mut tree, &"a".to_string(), "写周报与复盘").unwrap();
    assert_eq!(node(&tree, "a").title, "写周报与复盘");
}

#[test]
fn indent_task_becomes_child_of_previous_sibling() {
    let mut tree = sample();
    indent_task(&mut tree, &"b".to_string()).unwrap();
    assert_eq!(tree.len(), 1);
    assert_eq!(
        tree[0].children.last().map(|child| child.id.as_str()),
        Some("b")
    );
    assert_eq!(
        tree[0].children.last().map(|child| child.level),
        Some(TaskLevel::Second)
    );
}

#[test]
fn indent_first_task_is_rejected() {
    let mut tree = sample();
    let error = indent_task(&mut tree, &"a".to_string()).unwrap_err();
    assert_eq!(error.code, ERR_TASK_NO_PREVIOUS);
}

#[test]
fn indent_beyond_three_levels_is_rejected() {
    // p、q 同级，q 下面已经压了两级，整棵子树再降一级会到第四级。
    let mut tree = vec![
        task("p", "前", TaskLevel::First, false),
        task("q", "后", TaskLevel::First, false),
    ];
    add_child(&mut tree, &"q".to_string(), "q1".to_string(), "二级").unwrap();
    add_child(&mut tree, &"q1".to_string(), "q11".to_string(), "三级").unwrap();
    let error = indent_task(&mut tree, &"q".to_string()).unwrap_err();
    assert_eq!(error.code, ERR_TASK_DEPTH_LIMIT);
    assert_eq!(tree.len(), 2, "被拒绝的降级不能改动清单");
}

#[test]
fn indent_shifts_whole_subtree_levels() {
    let mut tree = vec![
        task("p", "前", TaskLevel::First, false),
        task("q", "后", TaskLevel::First, false),
    ];
    add_child(&mut tree, &"q".to_string(), "q1".to_string(), "二级").unwrap();
    indent_task(&mut tree, &"q".to_string()).unwrap();
    assert_eq!(tree.len(), 1);
    let moved = &tree[0].children[0];
    assert_eq!(moved.level, TaskLevel::Second);
    assert_eq!(moved.children[0].level, TaskLevel::Third);
}

#[test]
fn outdent_task_becomes_sibling_after_parent() {
    let mut tree = sample();
    outdent_task(&mut tree, &"a1".to_string()).unwrap();
    assert_eq!(tree.len(), 3);
    assert_eq!(tree[0].id, "a");
    assert_eq!(tree[1].id, "a1");
    assert_eq!(tree[1].level, TaskLevel::First);
}

#[test]
fn outdent_first_level_is_rejected() {
    let mut tree = sample();
    let error = outdent_task(&mut tree, &"a".to_string()).unwrap_err();
    assert_eq!(error.code, ERR_TASK_LEVEL_MIN);
}

#[test]
fn set_level_moves_subtree_and_reports_new_level() {
    let mut tree = sample();
    assert_eq!(
        set_level(&mut tree, &"b".to_string(), 1).unwrap(),
        TaskLevel::Second
    );
    assert_eq!(
        set_level(&mut tree, &"a1".to_string(), -1).unwrap(),
        TaskLevel::First
    );
    assert_eq!(
        set_level(&mut tree, &"a".to_string(), 0).unwrap(),
        TaskLevel::First
    );
}

#[test]
fn stats_and_counts_cover_whole_tree() {
    let mut tree = sample();
    toggle_task(&mut tree, &"a1".to_string());
    let stats = stats_for(&tree, &"a".to_string()).unwrap();
    assert_eq!((stats.done, stats.total), (1, 2));
    assert_eq!(done_count(&tree), 1);
    assert_eq!(total_count(&tree), 4);
    let parent = node(&tree, "a");
    assert_eq!(descendant_count(parent), 2);
    assert_eq!(parent.subtree_depth(), 2);
}

#[test]
fn sync_levels_repairs_stored_levels() {
    let mut tree = sample();
    tree[0].children[0].level = TaskLevel::Third;
    sync_levels(&mut tree);
    assert_eq!(tree[0].children[0].level, TaskLevel::Second);
    assert_eq!(tree[0].level, TaskLevel::First);
}

#[test]
fn indent_into_done_parent_reopens_it() {
    let mut tree = sample();
    // 把 a 手动置为已完成（子任务全完成），保持 a 在 b 前面，便于 b 降级到 a 之下。
    tree[0].done = true;
    for child in &mut tree[0].children {
        child.done = true;
    }
    assert!(node(&tree, "a").done, "子任务全完成后父任务已完成");

    indent_task(&mut tree, &"b".to_string()).expect("b 可以降到 a 下");
    let parent = node(&tree, "a");
    assert!(
        parent.children.iter().any(|child| child.id == "b"),
        "b 应成为 a 的子任务"
    );
    assert!(!parent.done, "移入未完成子任务后父级要变回未完成");
}

#[test]
fn take_subtree_removes_whole_subtree_and_normalizes() {
    let mut tree = sample();
    // a 已完成、子任务全完成，摘走其中一个已完成子任务后 a 仍应保持完成。
    tree[0].done = true;
    for child in &mut tree[0].children {
        child.done = true;
    }

    let taken = take_subtree(&mut tree, &"a1".to_string()).expect("a1 应被摘出");
    assert_eq!(taken.id, "a1");
    assert_eq!(taken.level, TaskLevel::Second);
    assert!(taken.done);

    assert!(
        find_task(&tree, &"a1".to_string()).is_none(),
        "源清单里不应再有 a1"
    );
    let parent = node(&tree, "a");
    assert_eq!(parent.children.len(), 1, "父任务只剩 a2");
    assert!(parent.done, "剩余子任务全完成时父任务保持完成");

    assert!(take_subtree(&mut tree, &"missing".to_string()).is_none());
    assert_eq!(total_count(&tree), 3, "摘不到的 id 不改变清单");
}

#[test]
fn take_subtree_reopens_parent_when_remaining_child_unfinished() {
    let mut tree = sample();
    tree[0].done = true;
    tree[0].children[0].done = true;
    // a2 保持未完成：摘走 a1 之后 a 只剩未完成的 a2，应回到未完成。
    let taken = take_subtree(&mut tree, &"a1".to_string()).expect("a1 应被摘出");
    assert!(taken.done);
    assert!(
        !node(&tree, "a").done,
        "剩余子任务未完成时父任务要变回未完成"
    );
}

#[test]
fn place_as_root_rebases_levels_and_inserts_at_index() {
    let mut target = vec![
        task("x", "甲", TaskLevel::First, false),
        task("y", "乙", TaskLevel::First, false),
    ];
    let mut moved = task("m", "移动", TaskLevel::Second, false);
    moved
        .children
        .push(task("m1", "子", TaskLevel::Third, false));

    place_as_root(&mut target, moved, 1).expect("层级在范围内应成功");

    assert_eq!(target.len(), 3);
    assert_eq!(target[1].id, "m", "按下标插入");
    assert_eq!(target[1].level, TaskLevel::First, "子树根变成一级");
    assert_eq!(
        target[1].children[0].level,
        TaskLevel::Second,
        "子任务层级跟着平移"
    );

    let mut appended = task("z", "末尾", TaskLevel::First, false);
    appended
        .children
        .push(task("z1", "子", TaskLevel::Second, false));
    place_as_root(&mut target, appended, 99).expect("超界下标应追加到末尾");
    assert_eq!(target.last().unwrap().id, "z");
}

#[test]
fn place_as_root_rejects_too_deep_subtree() {
    let mut target = sample();
    let mut deep = task("d", "一层", TaskLevel::Second, false);
    let mut second = task("d1", "二层", TaskLevel::Third, false);
    let mut third = task("d2", "三层", TaskLevel::Third, false);
    third
        .children
        .push(task("d3", "四层", TaskLevel::Third, false));
    second.children.push(third);
    deep.children.push(second);

    let before = total_count(&target);
    let err = place_as_root(&mut target, deep, 0).expect_err("四层子树应被拒绝");
    assert_eq!(err.code, ERR_TASK_DEPTH_LIMIT);
    assert_eq!(total_count(&target), before, "拒绝时清单不变");
}

#[test]
fn place_beside_matches_target_row_level() {
    let mut target = vec![
        task("x", "甲", TaskLevel::First, false),
        task("z", "丙", TaskLevel::First, false),
    ];
    // anchor y 是二级；n 放到 y 下半区 → 与 y 同级、插在它后面
    target[0]
        .children
        .push(task("y", "乙的子", TaskLevel::Second, false));

    place_beside(
        &mut target,
        task("n", "移动", TaskLevel::First, false),
        &"y".to_string(),
        false,
        2,
    )
    .expect("二级落点应成功");

    assert_eq!(
        target.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        vec!["x", "z"],
        "n 变成 y 的同级，不再是一级"
    );
    let x = &target[0];
    assert_eq!(
        x.children.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        vec!["y", "n"]
    );
    assert_eq!(x.children[1].level, TaskLevel::Second, "n 被重基为二级");
}

#[test]
fn place_beside_after_low_level_ancestor_lands_after_whole_tree() {
    let mut target = vec![
        task("a", "甲", TaskLevel::First, false),
        task("b", "乙", TaskLevel::First, false),
    ];
    target[0]
        .children
        .push(task("a1", "甲的子", TaskLevel::Second, false));
    target[0].children[0]
        .children
        .push(task("a1x", "甲的孙", TaskLevel::Third, false));

    // anchor 是三级的 a1x、目标层级 1：插到一级祖先 a 的整棵树之后
    place_beside(
        &mut target,
        task("m", "移动", TaskLevel::First, false),
        &"a1x".to_string(),
        false,
        1,
    )
    .expect("一级落点应成功");

    assert_eq!(
        target.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        vec!["a", "m", "b"]
    );
    assert_eq!(target[1].level, TaskLevel::First);
    assert_eq!(target[0].children.len(), 1, "a 的子树原样保留");
}

#[test]
fn place_beside_before_low_level_ancestor_lands_before_whole_tree() {
    let mut target = vec![
        task("a", "甲", TaskLevel::First, false),
        task("b", "乙", TaskLevel::First, false),
    ];
    target[0]
        .children
        .push(task("a1", "甲的子", TaskLevel::Second, false));

    place_beside(
        &mut target,
        task("m", "移动", TaskLevel::First, false),
        &"a1".to_string(),
        true,
        1,
    )
    .expect("一级落点应成功");

    assert_eq!(
        target.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        vec!["m", "a", "b"]
    );
}

#[test]
fn place_beside_rejects_too_deep() {
    let mut target = vec![task("x", "甲", TaskLevel::First, false)];
    target[0]
        .children
        .push(task("x1", "乙", TaskLevel::Second, false));
    target[0].children[0]
        .children
        .push(task("x2", "丙", TaskLevel::Third, false));

    // 两层子树放到三级：需要 3 + 2 - 1 = 4 层，超限
    let mut deep = task("d", "一层", TaskLevel::First, false);
    deep.children
        .push(task("d1", "二层", TaskLevel::Second, false));

    let before = total_count(&target);
    let err =
        place_beside(&mut target, deep, &"x2".to_string(), false, 3).expect_err("超限应被拒绝");
    assert_eq!(err.code, ERR_TASK_DEPTH_LIMIT);
    assert_eq!(total_count(&target), before, "拒绝时清单不变");
}

#[test]
fn place_beside_into_child_of_anchor_appends_at_end() {
    let mut target = vec![
        task("x", "甲", TaskLevel::First, false),
        task("z", "丙", TaskLevel::First, false),
    ];
    target[0]
        .children
        .push(task("y", "乙的子", TaskLevel::Second, false));

    // 目标层级比 anchor 深一级：成为 anchor 的子任务，追加到其子任务末尾
    place_beside(
        &mut target,
        task("n", "移动", TaskLevel::First, false),
        &"x".to_string(),
        true,
        2,
    )
    .expect("成为子任务应成功");

    assert_eq!(
        target.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        vec!["x", "z"],
        "n 不留在根层"
    );
    assert_eq!(
        target[0]
            .children
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        vec!["y", "n"],
        "追加在已有子任务之后，before 不参与判定"
    );
    assert_eq!(
        target[0].children[1].level,
        TaskLevel::Second,
        "n 被重基为二级"
    );
}

#[test]
fn place_beside_into_child_rejects_depth_over_limit() {
    let mut target = vec![task("x", "甲", TaskLevel::First, false)];
    target[0]
        .children
        .push(task("x1", "乙", TaskLevel::Second, false));

    let mut deep = task("d", "一层", TaskLevel::First, false);
    deep.children
        .push(task("d1", "二层", TaskLevel::Second, false));

    let before = total_count(&target);
    // 放到二级行 x1 下成为三级：两层子树需要 4 层，超限
    let err =
        place_beside(&mut target, deep, &"x1".to_string(), false, 3).expect_err("超限应被拒绝");
    assert_eq!(err.code, ERR_TASK_DEPTH_LIMIT);
    assert_eq!(total_count(&target), before, "拒绝时清单不变");
}

#[test]
fn place_beside_missing_anchor_is_error() {
    let mut target = sample();
    let err = place_beside(
        &mut target,
        task("m", "移动", TaskLevel::First, false),
        &"missing".to_string(),
        false,
        1,
    )
    .expect_err("anchor 不存在应报错");
    assert_eq!(err.code, ERR_TASK_NOT_FOUND);
}

#[test]
fn lane_counts_follow_tasks() {
    let lane = Lane {
        id: "l1".to_string(),
        name: "工作".to_string(),
        color: LANE_COLORS[0].to_string(),
        folded: false,
        tasks: sample(),
    };
    assert_eq!(lane.total_count(), 4);
    assert_eq!(lane.done_count(), 0);
}
