//! 任务树：计划看板与今日清单共用的分层任务结构，最多三级。
//!
//! 本模块只放纯规则：嵌套结构是唯一真实来源，层级由节点所处位置决定，节点上的
//! `level` 字段始终跟着位置同步。勾选连带、同级完成排序、层级增减、删除级联与
//! 字段校验都在这里实现；调用方负责生成 id，并把结果交给落盘层。

use serde::{Deserialize, Serialize};

use crate::domain::error::DomainError;
use crate::domain::model::Id;

/// 任务树允许的最大层级（需求 09 的 R09-11、10 的 R10-04）。
pub const MAX_TASK_DEPTH: u8 = 3;

/// 快速添加输入框的字数上限（需求 05 的 R05-09、10 的 R10-03）。
pub const MAX_QUICK_TITLE_CHARS: usize = 80;

/// 看板分组可选的六种配色（需求 09 的 R09-08）。
pub const LANE_COLORS: [&str; 6] = [
    "#07C160", "#576B95", "#A56A00", "#6B6B6B", "#7B5EA7", "#C0392B",
];

/// 新建分组的默认配色。
pub const DEFAULT_LANE_COLOR: &str = LANE_COLORS[0];

/// 任务不存在。
pub const ERR_TASK_NOT_FOUND: &str = "task-not-found";
/// 任务标题为空。
pub const ERR_TASK_TITLE_EMPTY: &str = "task-title-empty";
/// 层级已到上限。
pub const ERR_TASK_DEPTH_LIMIT: &str = "task-depth-limit";
/// 层级已到下限。
pub const ERR_TASK_LEVEL_MIN: &str = "task-level-min";
/// 前面没有同级任务，无法再降一级。
pub const ERR_TASK_NO_PREVIOUS: &str = "task-no-previous-sibling";
/// 分组名称为空。
pub const ERR_LANE_NAME_EMPTY: &str = "lane-name-empty";
/// 分组配色不在六选一之内。
pub const ERR_LANE_COLOR_INVALID: &str = "lane-color-invalid";
/// 类别名称为空。
pub const ERR_CATEGORY_NAME_EMPTY: &str = "category-name-empty";
/// 类别数量已到上限。
pub const ERR_CATEGORY_LIMIT: &str = "category-limit";

/// 看板类别数量上限（需求 09 的 R09-22）。
pub const MAX_CATEGORIES: usize = 20;
/// 类别名称的最大字数（需求 09 的 R09-22）。
pub const MAX_CATEGORY_NAME: usize = 24;
/// 「未分类」的固定虚拟 id：不落盘、不出现在类别列表里，只出现在视图与提示里。
pub const UNCATEGORIZED_ID: &str = "uncategorized";

/// 看板类别：一组分组的上一层归属。
///
/// 归属是一对多：一个类别装多个分组，一个分组只属于一个类别或「未分类」
/// （需求 09 的 R09-21）。类别只管归属与导航，不改变分组内部的任何任务规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    /// 类别 id。
    pub id: Id,
    /// 类别名称，最多 24 字（需求 09 的 R09-22）。
    pub name: String,
    /// 类别配色（与分组共用六色制）。
    pub color: String,
    /// 导航栏里是否折叠；只影响显示，不影响数据（需求 09 的 R09-25）。
    #[serde(default)]
    pub folded: bool,
}

/// 任务层级，最多三级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskLevel {
    /// 一级。
    First,
    /// 二级。
    Second,
    /// 三级。
    Third,
}

impl TaskLevel {
    /// 层级对应的深度值：一级为 1，三级为 3。
    pub const fn depth(self) -> u8 {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    /// 由深度值换回层级，超出 1–3 时夹到边界。
    pub fn from_depth(depth: u8) -> Self {
        match depth.clamp(1, MAX_TASK_DEPTH) {
            1 => Self::First,
            2 => Self::Second,
            _ => Self::Third,
        }
    }
}

/// 一条任务；子任务按显示顺序排列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskNode {
    /// 任务标识。
    pub id: Id,
    /// 任务标题；快速添加最多 80 字，详情与 Markdown 不限长度（需求 10 的 R10-03）。
    pub title: String,
    /// 是否已完成。
    pub done: bool,
    /// 层级。
    pub level: TaskLevel,
    /// 子任务。
    pub children: Vec<TaskNode>,
}

/// 直接子任务的完成统计。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskStats {
    /// 已完成条数。
    pub done: usize,
    /// 子任务总条数。
    pub total: usize,
}

impl TaskNode {
    /// 直接子任务的完成统计；没有子任务时为 `None`。
    pub fn stats(&self) -> Option<TaskStats> {
        if self.children.is_empty() {
            return None;
        }
        let done = self.children.iter().filter(|child| child.done).count();
        Some(TaskStats {
            done,
            total: self.children.len(),
        })
    }

    /// 整棵子树里的完成条数（含自身）。
    pub fn done_count(&self) -> usize {
        let own = if self.done { 1 } else { 0 };
        own + self
            .children
            .iter()
            .map(TaskNode::done_count)
            .sum::<usize>()
    }

    /// 整棵子树里的任务总条数（含自身）。
    pub fn total_count(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(TaskNode::total_count)
            .sum::<usize>()
    }

    /// 整棵子树的高度：只有自己时为 1。
    pub fn subtree_depth(&self) -> u8 {
        let child_depth = self
            .children
            .iter()
            .map(TaskNode::subtree_depth)
            .max()
            .unwrap_or(0);
        1 + child_depth
    }
}

/// 看板里的一个分组；每个分组自带一份任务树。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    /// 分组标识。
    pub id: Id,
    /// 分组名称。
    pub name: String,
    /// 分组配色（六选一）。
    pub color: String,
    /// 是否折叠。
    pub folded: bool,
    /// 分组内的任务。
    pub tasks: Vec<TaskNode>,
}

impl Lane {
    /// 分组内已完成的任务条数。
    pub fn done_count(&self) -> usize {
        done_count(&self.tasks)
    }

    /// 分组内的任务总条数。
    pub fn total_count(&self) -> usize {
        total_count(&self.tasks)
    }
}

/// 任务不存在时的统一错误。
pub fn task_not_found() -> DomainError {
    DomainError::new(ERR_TASK_NOT_FOUND, "任务不存在")
}

/// 校验并规整任务标题：去掉首尾空白，空标题报错（需求 10 的 R10-06）。
///
/// 需求 10 的 R10-03 明确详情弹窗与 Markdown 不限长度，所以这里只挡空标题；
/// 长度上限只作用于快速添加，见 [`normalize_quick_title`]。
pub fn normalize_task_title(raw: &str) -> Result<String, DomainError> {
    let title = raw.trim();
    if title.is_empty() {
        return Err(DomainError::new(ERR_TASK_TITLE_EMPTY, "标题不能为空"));
    }
    Ok(title.to_string())
}

/// 标题里会破坏 Markdown 单行解析的字符：换行与制表符会改变行数与层级。
fn is_breaking_char(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\t')
}

/// 任务标题的检查结果：是否含非法内容、清洗后的标题与提示文案。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleInspection {
    /// 是否含有会破坏 Markdown 解析的内容。
    pub has_issue: bool,
    /// 清洗后的标题，可直接回写输入框。
    pub cleaned: String,
    /// 给用户看的提示文案；没有问题时为空串。
    pub message: String,
}

/// 检查任务标题里是否含会破坏 Markdown 解析的字符，并给出清洗结果。
///
/// 规则：换行、回车、制表符会被替换成空格；行首的 `-`、`*`、`[ ]`、`[x]`
/// 会被识别成任务标记或完成状态，因此也一并去掉。清洗只作用于首尾与行首，
/// 不会改动标题正文（需求 09 的 R09-15 编辑弹窗）。
pub fn inspect_task_title(raw: &str) -> TitleInspection {
    let mut cleaned = String::with_capacity(raw.len());
    let mut previous_space = false;
    for ch in raw.chars() {
        let next = if is_breaking_char(ch) { ' ' } else { ch };
        if next == ' ' {
            if previous_space {
                continue;
            }
            previous_space = true;
        } else {
            previous_space = false;
        }
        cleaned.push(next);
    }
    let mut cleaned = cleaned.trim().to_string();
    // 行首任务标记与完成状态会被 Markdown 解析成别的语义，循环剥掉。
    loop {
        let before = cleaned.clone();
        for prefix in ["- ", "* ", "[ ] ", "[x] ", "[X] "] {
            if let Some(rest) = cleaned.strip_prefix(prefix) {
                cleaned = rest.trim_start().to_string();
            }
        }
        if cleaned == before {
            break;
        }
    }
    let has_issue = cleaned != raw.trim();
    let message = if has_issue {
        "标题里含有换行符或 Markdown 标记，导出时会变成别的任务行。请删掉这些字符，或点「合规」压成一行。".to_string()
    } else {
        String::new()
    };
    TitleInspection {
        has_issue,
        cleaned,
        message,
    }
}

/// 校验快速添加输入：空内容报错，超过 80 字按字符截断（需求 05 的 R05-09、10 的 R10-03）。
pub fn normalize_quick_title(raw: &str) -> Result<String, DomainError> {
    let title = raw.trim();
    if title.is_empty() {
        return Err(DomainError::new(ERR_TASK_TITLE_EMPTY, "任务标题不能为空"));
    }
    Ok(title.chars().take(MAX_QUICK_TITLE_CHARS).collect())
}

/// 校验并规整分组名：去除首尾空白，空名称报错。
pub fn normalize_lane_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(DomainError::new(ERR_LANE_NAME_EMPTY, "分组名称不能为空"));
    }
    Ok(name.to_string())
}

/// 校验分组配色是否属于六选一（需求 09 的 R09-08）。
pub fn validate_lane_color(color: &str) -> Result<(), DomainError> {
    if LANE_COLORS.contains(&color) {
        Ok(())
    } else {
        Err(DomainError::new(
            ERR_LANE_COLOR_INVALID,
            format!("分组配色只能是 {}", LANE_COLORS.join("、")),
        ))
    }
}

/// 校验并规整类别名：去除首尾空白，空名称报错，超长按字符截断（需求 09 的 R09-22）。
pub fn normalize_category_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(DomainError::new(
            ERR_CATEGORY_NAME_EMPTY,
            "类别名称不能为空",
        ));
    }
    Ok(name.chars().take(MAX_CATEGORY_NAME).collect())
}

/// 校验类别数量是否还在上限之内（需求 09 的 R09-22）。
///
/// # Errors
/// 已有 [`MAX_CATEGORIES`] 个类别时返回 [`ERR_CATEGORY_LIMIT`]。
pub fn ensure_category_capacity(existing: usize) -> Result<(), DomainError> {
    if existing >= MAX_CATEGORIES {
        return Err(DomainError::new(
            ERR_CATEGORY_LIMIT,
            format!("类别最多 {MAX_CATEGORIES} 个"),
        ));
    }
    Ok(())
}

/// 分组归属是否指向一个真实存在的类别；未分类（`None`）或指向已删类别都算无效。
pub fn category_assigned(categories: &[Category], category_id: &Option<Id>) -> bool {
    match category_id {
        Some(id) => categories.iter().any(|category| &category.id == id),
        None => false,
    }
}

/// 按 id 查任务，包含所有层级。
pub fn find_task<'a>(tasks: &'a [TaskNode], id: &Id) -> Option<&'a TaskNode> {
    for task in tasks {
        if task.id == *id {
            return Some(task);
        }
        if let Some(found) = find_task(&task.children, id) {
            return Some(found);
        }
    }
    None
}

/// 按 id 查任务并拿到可变引用，包含所有层级。
pub fn find_task_mut<'a>(tasks: &'a mut [TaskNode], id: &Id) -> Option<&'a mut TaskNode> {
    for task in tasks {
        if task.id == *id {
            return Some(task);
        }
        if let Some(found) = find_task_mut(&mut task.children, id) {
            return Some(found);
        }
    }
    None
}

/// 统计清单里已完成的任务条数，按整棵树累计。
pub fn done_count(tasks: &[TaskNode]) -> usize {
    tasks.iter().map(TaskNode::done_count).sum()
}

/// 统计清单里的任务总条数，按整棵树累计。
pub fn total_count(tasks: &[TaskNode]) -> usize {
    tasks.iter().map(TaskNode::total_count).sum()
}

/// 统计一条任务的直接子任务完成情况（需求 09 的 R09-11）。
pub fn stats_for(tasks: &[TaskNode], id: &Id) -> Option<TaskStats> {
    find_task(tasks, id).and_then(TaskNode::stats)
}

/// 统计一条任务的整棵子树里、除自身以外的任务条数。
pub fn descendant_count(task: &TaskNode) -> usize {
    task.total_count() - 1
}

/// 新建一条一级任务并追加到清单末尾（需求 10 的 R10-02）。
pub fn add_task(tasks: &mut Vec<TaskNode>, id: Id, title: &str) -> Result<(), DomainError> {
    let node = build_task(id, title, TaskLevel::First)?;
    tasks.push(node);
    Ok(())
}

/// 新建一条一级任务并插到清单最前面（需求 09 的 R09-12）。
pub fn add_task_to_top(tasks: &mut Vec<TaskNode>, id: Id, title: &str) -> Result<(), DomainError> {
    let node = build_task(id, title, TaskLevel::First)?;
    tasks.insert(0, node);
    Ok(())
}

/// 在指定任务下追加一条子任务，父任务已是三级时报错（需求 10 的 R10-07）。
///
/// 返回新任务的层级，方便应用层提示「第 N 级」。
pub fn add_child(
    tasks: &mut [TaskNode],
    parent_id: &Id,
    id: Id,
    title: &str,
) -> Result<TaskLevel, DomainError> {
    let parent = find_task(tasks, parent_id).ok_or_else(task_not_found)?;
    let child_depth = parent.level.depth() + 1;
    if child_depth > MAX_TASK_DEPTH {
        return Err(DomainError::new(
            ERR_TASK_DEPTH_LIMIT,
            format!("任务最多 {MAX_TASK_DEPTH} 级"),
        ));
    }
    let node = build_task(id, title, TaskLevel::from_depth(child_depth))?;
    let parent = find_task_mut(tasks, parent_id).ok_or_else(task_not_found)?;
    parent.children.push(node);
    Ok(TaskLevel::from_depth(child_depth))
}

/// 用已校验标题造一条新任务。
fn build_task(id: Id, title: &str, level: TaskLevel) -> Result<TaskNode, DomainError> {
    let title = normalize_task_title(title)?;
    Ok(TaskNode {
        id,
        title,
        done: false,
        level,
        children: Vec::new(),
    })
}

/// 改任务标题；空标题报错（需求 10 的 R10-06，详情不限长度）。
pub fn rename_task(tasks: &mut [TaskNode], id: &Id, title: &str) -> Result<(), DomainError> {
    let title = normalize_task_title(title)?;
    let task = find_task_mut(tasks, id).ok_or_else(task_not_found)?;
    task.title = title;
    Ok(())
}

/// 勾选或取消勾选一条任务：整棵子树同步，祖先据此重新判定完成。
///
/// 勾选父任务时子任务全部跟着勾选；子任务全部勾选后父任务自动勾选，
/// 任一子任务取消勾选时父任务随之取消（需求 09 的 R09-13、10 的 R10-05）。
/// `id` 不存在时返回 `false`。
pub fn toggle_task(tasks: &mut [TaskNode], id: &Id) -> bool {
    let Some(current) = find_task(tasks, id).map(|task| task.done) else {
        return false;
    };
    set_done(tasks, id, !current)
}

/// 把一条任务及其整棵子树写成指定完成状态，并重排同级顺序。
pub fn set_done(tasks: &mut [TaskNode], id: &Id, done: bool) -> bool {
    set_done_in(tasks, id, done).is_some()
}

/// 递归实现 [`set_done`]：命中返回 `Some(())`，未命中返回 `None`。
fn set_done_in(nodes: &mut [TaskNode], id: &Id, done: bool) -> Option<()> {
    if let Some(index) = nodes.iter().position(|task| task.id == *id) {
        set_subtree_done(&mut nodes[index], done);
        sort_completed(nodes);
        return Some(());
    }
    let mut touched = false;
    for task in nodes.iter_mut() {
        if set_done_in(&mut task.children, id, done).is_some() {
            touched = true;
            break;
        }
    }
    if !touched {
        return None;
    }
    reconcile_parents(nodes);
    sort_completed(nodes);
    Some(())
}

/// 整棵子树写成同一完成状态。
fn set_subtree_done(node: &mut TaskNode, done: bool) {
    node.done = done;
    for child in &mut node.children {
        set_subtree_done(child, done);
    }
}

/// 让每个有子任务的节点按「子任务全部完成」重算自己的完成状态。
fn reconcile_parents(nodes: &mut [TaskNode]) {
    for task in nodes.iter_mut() {
        if !task.children.is_empty() {
            task.done = task.children.iter().all(|child| child.done);
        }
    }
}

/// 同级任务按「未完成在前、完成后」稳定重排，并递归处理每层子任务
/// （需求 09 的 R09-13、10 的 R10-05）。
pub fn sort_completed(tasks: &mut [TaskNode]) {
    tasks.sort_by_key(|task| task.done);
    for task in tasks.iter_mut() {
        sort_completed(&mut task.children);
    }
}

/// 删除一条任务，连带删除它的整棵子树（需求 10 的 R10-08/R10-09）。
///
/// 删除后如果祖先的子任务全部完成，祖先自动变成已完成。`id` 不存在时返回 `false`。
pub fn remove_task(tasks: &mut Vec<TaskNode>, id: &Id) -> bool {
    remove_in(tasks, id)
}

/// 递归实现 [`remove_task`]。
fn remove_in(nodes: &mut Vec<TaskNode>, id: &Id) -> bool {
    if let Some(index) = nodes.iter().position(|task| task.id == *id) {
        nodes.remove(index);
        return true;
    }
    let mut removed = false;
    for task in nodes.iter_mut() {
        if remove_in(&mut task.children, id) {
            removed = true;
            break;
        }
    }
    if removed {
        reconcile_parents(nodes);
        sort_completed(nodes);
    }
    removed
}

/// 把任务降一级（Tab）：成为前一个同级任务的最后一个子任务，整棵子树跟着移动。
///
/// 前面没有同级任务时报 [`ERR_TASK_NO_PREVIOUS`]；子树任何一层会超过三级时报
/// [`ERR_TASK_DEPTH_LIMIT`]（需求 09 的 R09-14、10 的 R10-15）。
pub fn indent_task(tasks: &mut Vec<TaskNode>, id: &Id) -> Result<(), DomainError> {
    match indent_in(tasks, id) {
        Some(result) => {
            result?;
            normalize_after_move(tasks);
            Ok(())
        }
        None => Err(task_not_found()),
    }
}

/// 递归实现 [`indent_task`]：未命中返回 `None`。
fn indent_in(nodes: &mut Vec<TaskNode>, id: &Id) -> Option<Result<(), DomainError>> {
    if let Some(index) = nodes.iter().position(|task| task.id == *id) {
        if index == 0 {
            return Some(Err(DomainError::new(
                ERR_TASK_NO_PREVIOUS,
                "前面没有同级任务，无法再降一级",
            )));
        }
        let new_depth = nodes[index - 1].level.depth() + 1;
        let deepest = new_depth + nodes[index].subtree_depth() - 1;
        if deepest > MAX_TASK_DEPTH {
            return Some(Err(DomainError::new(
                ERR_TASK_DEPTH_LIMIT,
                format!("任务最多 {MAX_TASK_DEPTH} 级"),
            )));
        }
        let mut moved = nodes.remove(index);
        set_subtree_depth(&mut moved, new_depth);
        nodes[index - 1].children.push(moved);
        return Some(Ok(()));
    }
    for task in nodes.iter_mut() {
        if let Some(result) = indent_in(&mut task.children, id) {
            return Some(result);
        }
    }
    None
}

/// 把任务升一级（Shift+Tab）：成为原父任务的下一个同级任务，整棵子树跟着移动。
///
/// 已经是一级任务时报 [`ERR_TASK_LEVEL_MIN`]（需求 09 的 R09-14、10 的 R10-15）。
pub fn outdent_task(tasks: &mut Vec<TaskNode>, id: &Id) -> Result<(), DomainError> {
    if tasks.iter().any(|task| task.id == *id) {
        return Err(DomainError::new(ERR_TASK_LEVEL_MIN, "已经在第一级"));
    }
    match outdent_in(tasks, id) {
        Some(result) => {
            result?;
            normalize_after_move(tasks);
            Ok(())
        }
        None => Err(task_not_found()),
    }
}

/// 递归实现 [`outdent_task`]：未命中返回 `None`。
fn outdent_in(nodes: &mut Vec<TaskNode>, id: &Id) -> Option<Result<(), DomainError>> {
    for parent_index in 0..nodes.len() {
        let child_index = nodes[parent_index]
            .children
            .iter()
            .position(|child| child.id == *id);
        if let Some(child_index) = child_index {
            let parent_depth = nodes[parent_index].level.depth();
            let mut moved = nodes[parent_index].children.remove(child_index);
            set_subtree_depth(&mut moved, parent_depth);
            nodes.insert(parent_index + 1, moved);
            return Some(Ok(()));
        }
    }
    for task in nodes.iter_mut() {
        if let Some(result) = outdent_in(&mut task.children, id) {
            return Some(result);
        }
    }
    None
}

/// 按增量调整层级：正数降一级、负数升一级、0 不动。
///
/// 返回调整后的层级；无法移动时返回对应错误（需求 09 的 R09-14、10 的 R10-15）。
pub fn set_level(tasks: &mut Vec<TaskNode>, id: &Id, delta: i8) -> Result<TaskLevel, DomainError> {
    if delta > 0 {
        indent_task(tasks, id)?;
    } else if delta < 0 {
        outdent_task(tasks, id)?;
    }
    find_task(tasks, id)
        .map(|task| task.level)
        .ok_or_else(task_not_found)
}

/// 移动子树后的收尾：按「子任务全部完成」重算每一级父任务，再重排同级顺序。
///
/// 移入一个已完成的父级后，父级出现了未完成的子任务，必须变回未完成；
/// 这个结论还要沿祖先链继续向上传递，所以从根递归重算。
fn normalize_after_move(tasks: &mut [TaskNode]) {
    for task in tasks.iter_mut() {
        normalize_after_move(&mut task.children);
    }
    reconcile_parents(tasks);
    sort_completed(tasks);
}

/// 把一条任务连同它的整棵子树从清单里摘出来，返回摘到的子树。
///
/// 摘走后源清单按既有规则重算父任务完成态并重排同级顺序；`id` 不存在时返回
/// `None`，清单保持原样。调用方拿到子树后再用 [`place_as_root`] 放到别处。
pub fn take_subtree(tasks: &mut Vec<TaskNode>, id: &Id) -> Option<TaskNode> {
    let taken = take_in(tasks, id);
    if taken.is_some() {
        normalize_after_move(tasks);
    }
    taken
}

/// 递归实现 [`take_subtree`]：命中返回摘下的子树，未命中返回 `None`。
fn take_in(nodes: &mut Vec<TaskNode>, id: &Id) -> Option<TaskNode> {
    if let Some(index) = nodes.iter().position(|task| task.id == *id) {
        return Some(nodes.remove(index));
    }
    for task in nodes.iter_mut() {
        if let Some(taken) = take_in(&mut task.children, id) {
            return Some(taken);
        }
    }
    None
}

/// 把一棵子树作为一级任务插到清单的指定下标处，整棵子树的层级跟着平移。
///
/// 子树高度超过三级上限时报 [`ERR_TASK_DEPTH_LIMIT`]，清单保持原样；
/// 下标超出末尾时追加到末尾。插入后按既有规则重算父任务完成态并重排同级顺序。
///
/// # Errors
/// 子树层数超过 [`MAX_TASK_DEPTH`] 时返回 [`ERR_TASK_DEPTH_LIMIT`]。
pub fn place_as_root(
    tasks: &mut Vec<TaskNode>,
    mut subtree: TaskNode,
    index: usize,
) -> Result<(), DomainError> {
    if subtree.subtree_depth() > MAX_TASK_DEPTH {
        return Err(DomainError::new(
            ERR_TASK_DEPTH_LIMIT,
            format!("任务最多 {MAX_TASK_DEPTH} 级"),
        ));
    }
    set_subtree_depth(&mut subtree, TaskLevel::First.depth());
    tasks.insert(index.min(tasks.len()), subtree);
    normalize_after_move(tasks);
    Ok(())
}

/// 把一棵子树插到「anchor 所在位置」的同级列表里：与目标层级的那个节点同级，插在它前/后。
///
/// `level` 小于 anchor 层级时，目标节点是 anchor 在该层级上的祖先；插在祖先之后
/// 即落在祖先整棵树之后。`level` 恰好比 anchor 层级深一级时表示「成为 anchor 的
/// 子任务」，此时 `before` 不参与判定，子树追加到 anchor 子任务的末尾；再深一级
/// 无法确定父级，按 anchor 不存在处理。子树高度 + 目标层级超过三级上限时报
/// [`ERR_TASK_DEPTH_LIMIT`]，清单保持原样；anchor 不在清单里时报 [`task_not_found`]。
/// 插入后按既有规则重算父任务完成态并重排同级顺序（完成排序优先）。
///
/// # Errors
/// 层数超限返回 [`ERR_TASK_DEPTH_LIMIT`]；anchor 不存在返回「任务不存在」。
pub fn place_beside(
    tasks: &mut Vec<TaskNode>,
    mut subtree: TaskNode,
    anchor: &Id,
    before: bool,
    level: u8,
) -> Result<(), DomainError> {
    let level = level.clamp(1, MAX_TASK_DEPTH);
    let anchor_depth = depth_in(tasks, anchor, 1).ok_or_else(task_not_found)?;
    if subtree.subtree_depth() + level - 1 > MAX_TASK_DEPTH {
        return Err(DomainError::new(
            ERR_TASK_DEPTH_LIMIT,
            format!("任务最多 {MAX_TASK_DEPTH} 级"),
        ));
    }
    if level == anchor_depth + 1 {
        let parent = find_task_mut(tasks, anchor).ok_or_else(task_not_found)?;
        set_subtree_depth(&mut subtree, level);
        parent.children.push(subtree);
        normalize_after_move(tasks);
        return Ok(());
    }
    if level > anchor_depth + 1 || !insert_beside(tasks, subtree, anchor, before, level, 1) {
        return Err(task_not_found());
    }
    normalize_after_move(tasks);
    Ok(())
}

/// 查任务在树里的层级，根为一级；找不到返回 `None`。
fn depth_in(tasks: &[TaskNode], id: &Id, depth: u8) -> Option<u8> {
    for task in tasks {
        if task.id == *id {
            return Some(depth);
        }
        if let Some(found) = depth_in(&task.children, id, depth + 1) {
            return Some(found);
        }
    }
    None
}

/// 递归实现 [`place_beside`]：命中返回 `true` 并已插入，未命中返回 `false` 且不动清单。
fn insert_beside(
    nodes: &mut Vec<TaskNode>,
    subtree: TaskNode,
    anchor: &Id,
    before: bool,
    level: u8,
    depth: u8,
) -> bool {
    if depth == level {
        let Some(index) = nodes
            .iter()
            .position(|node| node.id == *anchor || find_task(&node.children, anchor).is_some())
        else {
            return false;
        };
        let mut node = subtree;
        set_subtree_depth(&mut node, depth);
        nodes.insert(if before { index } else { index + 1 }, node);
        return true;
    }
    for node in nodes.iter_mut() {
        if node.id != *anchor && find_task(&node.children, anchor).is_none() {
            continue;
        }
        return insert_beside(
            &mut node.children,
            subtree,
            anchor,
            before,
            level,
            depth + 1,
        );
    }
    false
}

/// 把整棵子树的层级改成从 `depth` 开始的连续值。
fn set_subtree_depth(node: &mut TaskNode, depth: u8) {
    node.level = TaskLevel::from_depth(depth);
    for child in &mut node.children {
        set_subtree_depth(child, depth + 1);
    }
}

/// 把每棵子树的层级按嵌套位置重新同步：根节点一律一级，子任务逐层加一。
///
/// 供外部数据接入时纠正 `level` 字段与嵌套位置不一致的情况。
pub fn sync_levels(tasks: &mut [TaskNode]) {
    for task in tasks.iter_mut() {
        set_subtree_depth(task, TaskLevel::First.depth());
    }
}
