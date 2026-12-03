//! 任务类命令共用的数据转换、视图拼装与提交入口。
//!
//! 模板、计划看板和今日清单在前端与共享域里都是「带 `level` 的扁平任务列表」，
//! 而领域层 `task_tree` 以嵌套结构为唯一真实来源。本模块负责两边互转、拼装前端
//! 直接消费的视图，并提供「改一个共享域 → 提交版本 → 落盘 → 广播」的统一入口，
//! 避免三组命令各写一份。

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager};

use crate::app::commands::ui;
use crate::app::state::AppState;
use crate::app::{engine, state};
use crate::domain::clock;
use crate::domain::error::DomainError;
use crate::domain::markdown;
use crate::domain::model::{CommandError, Id, SharedData, ToastConfig, ToastKind};
use crate::domain::task_tree::{
    self, Category, Lane, MAX_TASK_DEPTH, TaskLevel, TaskNode, TaskStats, UNCATEGORIZED_ID,
};

/// 扁平任务数据格式不对时的业务码。
pub const CODE_INVALID_PAYLOAD: &str = "task-invalid-payload";

/// 共享数据尚未初始化时的业务码。
pub const CODE_NOT_INITIALIZED: &str = "data-not-initialized";

/// 看板分组默认宽度（像素）。
pub const DEFAULT_LANE_WIDTH: u32 = 360;

/// 看板分组宽度下限（像素）。
pub const MIN_LANE_WIDTH: u32 = 240;

/// 看板分组宽度上限（像素）。
pub const MAX_LANE_WIDTH: u32 = 600;

/// 共享域名称。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// 模板列表。
    Templates,
    /// 计划看板。
    Board,
    /// 今日清单。
    Today,
}

impl Domain {
    /// 域名称，与 `SharedStore::save_domains` 使用的字符串一致。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Templates => "templates",
            Self::Board => "board",
            Self::Today => "today",
        }
    }

    /// 取共享数据里对应的原始 JSON。
    fn slot(self, data: &mut SharedData) -> &mut Value {
        match self {
            Self::Templates => &mut data.templates,
            Self::Board => &mut data.board,
            Self::Today => &mut data.today,
        }
    }
}

/// 扁平任务：与前端 `TaskItem` 逐字段对应，额外字段原样保留。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    /// 任务标识。
    pub id: Id,
    /// 任务标题。
    pub title: String,
    /// 层级 1–3。
    pub level: u8,
    /// 是否已完成。
    pub done: bool,
    /// 前端附加字段（优先级、截止日期、标签等），原样透传。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TaskItem {
    /// 新建一条未完成任务；写入当前时刻作为创建时间。
    pub fn new(id: Id, title: impl Into<String>, level: u8, done: bool) -> Self {
        Self {
            id,
            title: title.into(),
            level: level.clamp(1, MAX_TASK_DEPTH),
            done,
            extra: Map::new(),
        }
    }

    /// 层级夹到 1–3。
    pub fn depth(&self) -> u8 {
        self.level.clamp(1, MAX_TASK_DEPTH)
    }

    /// 创建时间（毫秒时间戳）；旧存档没有时为 `None`。
    pub fn created_at(&self) -> Option<i64> {
        self.extra.get(CREATED_AT_KEY).and_then(Value::as_i64)
    }

    /// 完成时间（毫秒时间戳）；未完成或旧存档没有时为 `None`。
    pub fn completed_at(&self) -> Option<i64> {
        self.extra.get(COMPLETED_AT_KEY).and_then(Value::as_i64)
    }
}

/// 任务创建时间在附加字段里的键名，序列化后仍是任务自己的字段。
pub const CREATED_AT_KEY: &str = "createdAt";

/// 任务完成时间在附加字段里的键名。
pub const COMPLETED_AT_KEY: &str = "completedAt";

/// 按完成状态补写时间戳：未完成清掉完成时间，已完成且缺完成时间就补 `now`，
/// 任何任务缺创建时间都补 `now`。
pub fn stamp_times(items: &mut [TaskItem], now: i64) {
    for item in items {
        if item.created_at().is_none() {
            item.extra
                .insert(CREATED_AT_KEY.to_string(), Value::from(now));
        }
        if item.done {
            if item.completed_at().is_none() {
                item.extra
                    .insert(COMPLETED_AT_KEY.to_string(), Value::from(now));
            }
        } else {
            item.extra.remove(COMPLETED_AT_KEY);
        }
    }
}

/// 分组默认展示模式。
fn default_lane_mode() -> String {
    "card".to_string()
}

/// 默认分组宽度。
const fn default_lane_width() -> u32 {
    DEFAULT_LANE_WIDTH
}

/// 模板的存储结构。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateData {
    /// 模板标识。
    pub id: Id,
    /// 模板名称。
    pub name: String,
    /// 模板条目。
    pub items: Vec<TaskItem>,
}

/// 看板分组的存储结构：在领域 `Lane` 之外保留行号与展示模式。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneData {
    /// 分组标识。
    pub id: Id,
    /// 分组名称。
    pub name: String,
    /// 分组配色。
    pub color: String,
    /// 是否折叠。
    #[serde(default)]
    pub folded: bool,
    /// 展示模式：`card` 或 `md`。
    #[serde(default = "default_lane_mode")]
    pub mode: String,
    /// 分组内任务。
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
}

impl LaneData {
    /// 新建空分组。
    pub fn empty(id: Id, name: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            color: color.into(),
            folded: false,
            mode: default_lane_mode(),
            tasks: Vec::new(),
        }
    }

    /// 换成领域层的 `Lane`。
    pub fn to_domain(&self) -> Lane {
        Lane {
            id: self.id.clone(),
            name: self.name.clone(),
            color: self.color.clone(),
            folded: self.folded,
            tasks: forest_of(&self.tasks),
        }
    }
}

/// 看板的存储结构。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardData {
    /// 全部分组。
    #[serde(default)]
    pub lanes: Vec<LaneData>,
    /// 分组宽度。
    #[serde(default = "default_lane_width")]
    pub lane_width: u32,
    /// 卡片视图是否隐藏已完成任务；只影响显示，数据与计数不变。
    #[serde(default)]
    pub hide_done: bool,
    /// 卡片视图是否把超出一行的标题折叠成单行省略号；只影响显示。
    #[serde(default)]
    pub fold_title: bool,
    /// 全部类别，按显示顺序；旧存档缺省为空列表（需求 09 的 R09-21）。
    #[serde(default)]
    pub categories: Vec<Category>,
    /// 分组归属：一个分组至多一条，缺省视为未分类。
    #[serde(default)]
    pub assignments: Vec<LaneCategory>,
}

impl Default for BoardData {
    fn default() -> Self {
        Self {
            lanes: Vec::new(),
            lane_width: DEFAULT_LANE_WIDTH,
            hide_done: false,
            fold_title: false,
            categories: Vec::new(),
            assignments: Vec::new(),
        }
    }
}

/// 分组归属记录：分组 → 类别，一对多的一端（需求 09 的 R09-21）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneCategory {
    /// 分组 id。
    pub lane_id: Id,
    /// 所属类别 id；为 `None` 表示未分类。
    pub category_id: Option<Id>,
}

impl BoardData {
    /// 查一个分组的类别 id；未记录或指向已删类别时按未分类返回。
    pub fn category_of_lane(&self, lane_id: &Id) -> Option<&Id> {
        let assigned = self
            .assignments
            .iter()
            .find(|item| &item.lane_id == lane_id)
            .and_then(|item| item.category_id.as_ref());
        match assigned {
            Some(id) if self.categories.iter().any(|c| &c.id == id) => Some(id),
            _ => None,
        }
    }

    /// 把分组归入类别；`None` 即未分类。指向不存在类别时按未分类处理。
    pub fn assign_lane(&mut self, lane_id: &Id, category_id: Option<Id>) {
        let valid = category_id
            .as_ref()
            .is_some_and(|id| self.categories.iter().any(|c| &c.id == id));
        let target = if valid { category_id } else { None };
        if let Some(item) = self
            .assignments
            .iter_mut()
            .find(|item| &item.lane_id == lane_id)
        {
            item.category_id = target;
        } else {
            self.assignments.push(LaneCategory {
                lane_id: lane_id.clone(),
                category_id: target,
            });
        }
    }

    /// 清掉指向已删类别的归属，并移除已删分组的归属记录。
    pub fn tidy_assignments(&mut self) {
        self.assignments
            .retain(|item| self.lanes.iter().any(|lane| lane.id == item.lane_id));
        for item in &mut self.assignments {
            if let Some(id) = &item.category_id
                && !self.categories.iter().any(|c| &c.id == id)
            {
                item.category_id = None;
            }
        }
    }
}

/// 视图里的任务项：附带直接子任务统计。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskViewItem {
    /// 任务标识。
    pub id: Id,
    /// 任务标题。
    pub title: String,
    /// 层级。
    pub level: u8,
    /// 是否完成。
    pub done: bool,
    /// 直接子任务统计；没有子任务时为 `None`。
    pub children: Option<TaskStats>,
    /// 创建时间（毫秒时间戳）；旧数据缺省时不输出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<i64>,
    /// 完成时间（毫秒时间戳）；未完成时不输出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
}

/// 今日任务视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayView {
    /// 清单条目。
    pub items: Vec<TaskViewItem>,
    /// 已完成数。
    pub done: usize,
    /// 总数。
    pub total: usize,
    /// 顶部日期文案。
    pub date_text: String,
    /// 是否处于 Markdown 视图。
    pub markdown_mode: bool,
    /// 清单序列化后的 Markdown 文本。
    pub markdown_text: String,
}

/// 模板视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateView {
    /// 模板标识。
    pub id: Id,
    /// 模板名称。
    pub name: String,
    /// 模板条目。
    pub items: Vec<TaskViewItem>,
}

/// 模板管理页整页视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplatesView {
    /// 全部模板。
    pub templates: Vec<TemplateView>,
    /// 当前选中的模板 id。
    pub selected_id: Id,
    /// 是否处于 Markdown 视图。
    pub markdown_mode: bool,
    /// 选中模板的 Markdown 文本。
    pub markdown_text: String,
}

/// 追加弹窗里的一个条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateAppendItem {
    /// 条目 id。
    pub item_id: Id,
    /// 条目标题。
    pub title: String,
    /// 条目层级。
    pub level: u8,
    /// 今日是否已有同名条目。
    pub in_today: bool,
}

/// 追加弹窗视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateAppendView {
    /// 来源模板 id。
    pub template_id: Id,
    /// 可勾选条目。
    pub items: Vec<TemplateAppendItem>,
    /// 当前勾选的条目 id。
    pub checked_ids: Vec<Id>,
    /// 是否至少勾选一条。
    pub can_append: bool,
    /// 勾选计数文案。
    pub count_text: String,
}

/// 看板分组视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneView {
    /// 分组标识。
    pub id: Id,
    /// 分组名称。
    pub name: String,
    /// 分组配色。
    pub color: String,
    /// 是否折叠。
    pub folded: bool,
    /// 展示模式。
    pub mode: String,
    /// 所属类别 id；未分类为 `uncategorized`（需求 09 的 R09-21）。
    pub category_id: String,
    /// 分组内任务。
    ///
    /// 契约：按显示顺序的**归一化前序**扁平表——层级从 1 开始逐层加一，`level == 1`
    /// 即一棵任务树的根，子树的所有行紧跟在根之后。看板的任务拖动靠这条不变量把
    /// 任意一行映射回它所属的一级任务，改动 `task_views` 的输出顺序会静默破坏落点计算。
    pub tasks: Vec<TaskViewItem>,
    /// 分组任务的 Markdown 文本。
    pub md_text: String,
    /// 已完成数。
    pub done: usize,
    /// 任务总数。
    pub total: usize,
}

/// 看板类别视图：导航栏里的一行（需求 09 的 R09-24）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryView {
    /// 类别 id；未分类为 `uncategorized`。
    pub id: Id,
    /// 显示名。
    pub name: String,
    /// 配色。
    pub color: String,
    /// 是否折叠。
    pub folded: bool,
    /// 该类下分组数（导航栏右侧显示的数量）。
    pub lane_count: usize,
    /// 该类下已完成任务总数。
    pub done: usize,
    /// 该类下任务总数。
    pub total: usize,
    /// 该类下分组 id 列表，按看板显示顺序；前端只按它过滤，不算归属。
    pub lane_ids: Vec<Id>,
}

/// 看板整页视图。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardView {
    /// 全部分组。
    pub lanes: Vec<LaneView>,
    /// 分组宽度。
    pub lane_width: u32,
    /// 全部已完成数。
    pub done: usize,
    /// 全部任务数。
    pub total: usize,
    /// 卡片视图是否隐藏已完成任务。
    pub hide_done: bool,
    /// 卡片视图是否折叠超出一行的任务标题。
    pub fold_title: bool,
    /// 按显示顺序的类别视图；无类别时为空，前端不渲染导航栏。
    pub categories: Vec<CategoryView>,
}

/// 分组管理弹窗里的一行草稿。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    /// 分组标识。
    pub id: Id,
    /// 分组名称。
    pub name: String,
    /// 分组配色。
    pub color: String,
}

/// 生成一个进程内唯一的标识。
pub fn new_id(prefix: &str) -> Id {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{}{seq:x}", engine::now_ms())
}

/// 扁平任务格式错误。
pub fn invalid_payload(detail: &str) -> DomainError {
    DomainError::new(
        CODE_INVALID_PAYLOAD,
        format!("任务数据格式不正确：{detail}"),
    )
}

/// 数据尚未初始化。
pub fn not_initialized() -> DomainError {
    DomainError::new(CODE_NOT_INITIALIZED, "共享数据尚未初始化")
}

/// 把 JSON 数组解析成扁平任务列表。
///
/// # Errors
/// 结构不符合 `TaskItem` 时返回 [`CODE_INVALID_PAYLOAD`]。
pub fn parse_items(value: &Value) -> Result<Vec<TaskItem>, DomainError> {
    serde_json::from_value(value.clone()).map_err(|err| {
        eprintln!("[tasks] 解析任务列表 JSON 失败：{err}");
        invalid_payload(&err.to_string())
    })
}

/// 把模板域 JSON 解析成模板列表。
///
/// # Errors
/// 结构不符合模板结构时返回 [`CODE_INVALID_PAYLOAD`]。
pub fn parse_templates(value: &Value) -> Result<Vec<TemplateData>, DomainError> {
    serde_json::from_value(value.clone()).map_err(|err| {
        eprintln!("[templates] 解析模板 JSON 失败：{err}");
        invalid_payload(&err.to_string())
    })
}

/// 把看板域 JSON 解析成看板结构。
///
/// # Errors
/// 结构不符合看板结构时返回 [`CODE_INVALID_PAYLOAD`]。
pub fn parse_board(value: &Value) -> Result<BoardData, DomainError> {
    serde_json::from_value(value.clone()).map_err(|err| {
        eprintln!("[board] 解析看板 JSON 失败：{err}");
        invalid_payload(&err.to_string())
    })
}

/// 由扁平任务还原嵌套任务树，层级按顺序重新归一。
pub fn forest_of(items: &[TaskItem]) -> Vec<TaskNode> {
    let mut cursor = 0;
    build_level(items, &mut cursor, 1)
}

/// 递归收集某一层级的任务；层级跳跃按父级加一处理，超过三级压到三级。
fn build_level(items: &[TaskItem], cursor: &mut usize, level: u8) -> Vec<TaskNode> {
    let mut out = Vec::new();
    while *cursor < items.len() {
        let item = &items[*cursor];
        if item.depth() < level {
            break;
        }
        *cursor += 1;
        let children = if level < MAX_TASK_DEPTH {
            build_level(items, cursor, level + 1)
        } else {
            Vec::new()
        };
        out.push(TaskNode {
            id: item.id.clone(),
            title: item.title.clone(),
            done: item.done,
            level: TaskLevel::from_depth(level),
            children,
        });
    }
    out
}

/// 把嵌套任务树拉平，并带回每条任务原有的附加字段。
pub fn flatten_forest(nodes: &[TaskNode]) -> Vec<TaskItem> {
    let mut out = Vec::new();
    push_flat(nodes, 1, &mut out);
    out
}

/// 递归写出扁平任务。
fn push_flat(nodes: &[TaskNode], level: u8, out: &mut Vec<TaskItem>) {
    for node in nodes {
        out.push(TaskItem {
            id: node.id.clone(),
            title: node.title.clone(),
            level: level.clamp(1, MAX_TASK_DEPTH),
            done: node.done,
            extra: Map::new(),
        });
        push_flat(&node.children, level + 1, out);
    }
}

/// 按 id 收集附加字段，供编辑后重新拼回扁平列表。
pub fn extras_of(items: &[TaskItem]) -> HashMap<Id, Map<String, Value>> {
    items
        .iter()
        .filter(|item| !item.extra.is_empty())
        .map(|item| (item.id.clone(), item.extra.clone()))
        .collect()
}

/// 把嵌套任务树拉平并恢复附加字段。
pub fn flatten_with_extras(
    nodes: &[TaskNode],
    extras: &HashMap<Id, Map<String, Value>>,
) -> Vec<TaskItem> {
    let mut items = flatten_forest(nodes);
    for item in &mut items {
        if let Some(extra) = extras.get(&item.id) {
            item.extra = extra.clone();
        }
    }
    items
}

/// 拖拽重排的统一结果：移动了什么，或无效落点。
#[derive(Debug, PartialEq)]
pub enum ReorderOutcome {
    /// 已移动：带任务标题与落点层级，供提示条展示。
    Moved { title: String, level: u8 },
    /// 任务或锚点不存在、拖到自己子树内等无效落点，清单保持原样。
    Missing,
    /// 落点与原位置相同，清单实际未变。
    Unchanged,
}

/// 把扁平任务重排到锚点行前/后或成为锚点的子任务（看板、今日、模板共用的拖拽规则）。
///
/// 规则与 [`task_tree::place_beside`] 一致：拖到自己子树内视为无效；落点层级 +
/// 子树高度超过 [`task_tree::MAX_TASK_DEPTH`] 时返回层级超限错误。
///
/// # Errors
/// 层数超限返回层级错误；任务或锚点不存在返回 `ReorderOutcome::Missing`。
pub fn reorder_to_anchor(
    items: &mut Vec<TaskItem>,
    task_id: &Id,
    anchor_id: &Id,
    before: bool,
    level: u8,
) -> Result<ReorderOutcome, CommandError> {
    if task_id == anchor_id {
        return Ok(ReorderOutcome::Missing);
    }
    let extras = extras_of(items);
    let mut forest = forest_of(items);
    let Some(node) = task_tree::find_task(&forest, task_id) else {
        return Ok(ReorderOutcome::Missing);
    };
    if task_tree::find_task(std::slice::from_ref(node), anchor_id).is_some() {
        return Ok(ReorderOutcome::Missing);
    }
    let title = node.title.clone();
    let before_items = items.clone();
    let subtree = task_tree::take_subtree(&mut forest, task_id)
        .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    task_tree::place_beside(&mut forest, subtree, anchor_id, before, level)?;
    *items = flatten_with_extras(&forest, &extras);
    if *items == before_items {
        return Ok(ReorderOutcome::Unchanged);
    }
    Ok(ReorderOutcome::Moved { title, level })
}

/// 把扁平任务序列化成模板与今日清单共用的 Markdown 方言。
pub fn markdown_of(items: &[TaskItem]) -> String {
    markdown_of_visible(items, true)
}

/// 按显示已完成状态序列化任务 Markdown；过滤时已完成任务及其后代均隐藏。
pub fn markdown_of_visible(items: &[TaskItem], show_done: bool) -> String {
    markdown::to_markdown_with_done(&forest_of(items), show_done)
}

/// 解析 Markdown 文本，按同下标复用旧任务的 id 与附加字段（与前端 Mock 一致）。
pub fn parse_markdown_items(text: &str, previous: &[TaskItem]) -> Vec<TaskItem> {
    let parsed = markdown::parse_markdown(text, || new_id("i"));
    let mut items = flatten_forest(&parsed);
    for (index, item) in items.iter_mut().enumerate() {
        if let Some(old) = previous.get(index) {
            item.id = old.id.clone();
            item.extra = old.extra.clone();
        }
    }
    items
}

/// 统计一条任务的直接子任务，按扁平顺序扫描。
pub fn stats_at(items: &[TaskItem], index: usize) -> Option<TaskStats> {
    let item = items.get(index)?;
    let level = item.depth();
    let mut total = 0;
    let mut done = 0;
    let mut cursor = index + 1;
    while cursor < items.len() && items[cursor].depth() > level {
        if items[cursor].depth() == level + 1 {
            total += 1;
            if items[cursor].done {
                done += 1;
            }
        }
        cursor += 1;
    }
    (total > 0).then_some(TaskStats { done, total })
}

/// 拼装带子任务统计的任务视图列表。
pub fn task_views(items: &[TaskItem]) -> Vec<TaskViewItem> {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| TaskViewItem {
            id: item.id.clone(),
            title: item.title.clone(),
            level: item.depth(),
            done: item.done,
            children: stats_at(items, index),
            created_at: item.created_at(),
            completed_at: item.completed_at(),
        })
        .collect()
}

/// 统计扁平清单里已完成的条数。
pub fn done_count(items: &[TaskItem]) -> usize {
    items.iter().filter(|item| item.done).count()
}

/// 生成顶部日期文案，如「11 月 25 日 · 周二」。
pub fn date_text(now_ms: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
    let (_, month, day, weekday) = clock::local_date(now_ms);
    let index = usize::try_from(weekday.clamp(1, 7) - 1).unwrap_or(0);
    format!("{month} 月 {day} 日 · {}", WEEKDAYS[index])
}

/// 按当前时刻拼装今日任务视图。
pub fn today_view(items: &[TaskItem], markdown_mode: bool) -> TodayView {
    today_view_at(items, markdown_mode, engine::now_ms())
}

/// 按指定时刻拼装今日任务视图，供测试固定日期。
pub fn today_view_at(items: &[TaskItem], markdown_mode: bool, now_ms: i64) -> TodayView {
    TodayView {
        items: task_views(items),
        done: done_count(items),
        total: items.len(),
        date_text: date_text(now_ms),
        markdown_mode,
        markdown_text: markdown_of(items),
    }
}

/// 拼装模板管理页视图。
pub fn templates_view(
    templates: &[TemplateData],
    selected: Option<&Id>,
    markdown_mode: bool,
) -> TemplatesView {
    let views: Vec<TemplateView> = templates
        .iter()
        .map(|template| TemplateView {
            id: template.id.clone(),
            name: template.name.clone(),
            items: task_views(&template.items),
        })
        .collect();
    let selected_id = selected
        .filter(|id| templates.iter().any(|template| &template.id == *id))
        .cloned()
        .or_else(|| templates.first().map(|template| template.id.clone()))
        .unwrap_or_default();
    let markdown_text = templates
        .iter()
        .find(|template| template.id == selected_id)
        .map(|template| markdown_of(&template.items))
        .unwrap_or_default();
    TemplatesView {
        templates: views,
        selected_id,
        markdown_mode,
        markdown_text,
    }
}

/// 拼装看板视图。
pub fn board_view(board: &BoardData) -> BoardView {
    let lanes: Vec<LaneView> = board
        .lanes
        .iter()
        .map(|lane| LaneView {
            id: lane.id.clone(),
            name: lane.name.clone(),
            color: lane.color.clone(),
            folded: lane.folded,
            mode: lane.mode.clone(),
            category_id: board
                .category_of_lane(&lane.id)
                .cloned()
                .unwrap_or_else(|| UNCATEGORIZED_ID.to_string()),
            tasks: task_views(&lane.tasks),
            md_text: markdown_of_visible(&lane.tasks, !board.hide_done),
            done: done_count(&lane.tasks),
            total: lane.tasks.len(),
        })
        .collect();
    let categories = category_views(board, &lanes);
    let total = board.lanes.iter().map(|lane| lane.tasks.len()).sum();
    let done = board.lanes.iter().map(|lane| done_count(&lane.tasks)).sum();
    BoardView {
        lanes,
        lane_width: board.lane_width,
        done,
        total,
        hide_done: board.hide_done,
        fold_title: board.fold_title,
        categories,
    }
}

/// 拼装类别视图：未分类行按需补在末尾（需求 09 的 R09-24）。
///
/// 只要有未归属的分组就出「未分类」行；全部分组都有类别时不占一行。
fn category_views(board: &BoardData, lanes: &[LaneView]) -> Vec<CategoryView> {
    let mut views: Vec<CategoryView> = board
        .categories
        .iter()
        .map(|category| CategoryView {
            id: category.id.clone(),
            name: category.name.clone(),
            color: category.color.clone(),
            folded: category.folded,
            lane_count: 0,
            done: 0,
            total: 0,
            lane_ids: Vec::new(),
        })
        .collect();
    for lane in lanes {
        let index = views.iter().position(|view| view.id == lane.category_id);
        let Some(index) = index else {
            continue;
        };
        views[index].done += lane.done;
        views[index].total += lane.total;
        views[index].lane_count += 1;
        views[index].lane_ids.push(lane.id.clone());
    }
    let uncategorized = lanes
        .iter()
        .any(|lane| lane.category_id == UNCATEGORIZED_ID);
    if uncategorized {
        let mut view = CategoryView {
            id: UNCATEGORIZED_ID.to_string(),
            name: "未分类".to_string(),
            color: "#6B6B6B".to_string(),
            folded: false,
            lane_count: 0,
            done: 0,
            total: 0,
            lane_ids: Vec::new(),
        };
        for lane in lanes
            .iter()
            .filter(|lane| lane.category_id == UNCATEGORIZED_ID)
        {
            view.done += lane.done;
            view.total += lane.total;
            view.lane_count += 1;
            view.lane_ids.push(lane.id.clone());
        }
        views.push(view);
    }
    views
}

/// 拼装追加弹窗视图。
pub fn append_view(
    template: Option<&TemplateData>,
    today: &[TaskItem],
    checked: &BTreeSet<Id>,
) -> TemplateAppendView {
    let titles: BTreeSet<String> = today.iter().map(|item| item.title.clone()).collect();
    let items: Vec<TemplateAppendItem> = template
        .map(|template| {
            template
                .items
                .iter()
                .map(|item| TemplateAppendItem {
                    item_id: item.id.clone(),
                    title: item.title.clone(),
                    level: item.depth(),
                    in_today: titles.contains(&item.title),
                })
                .collect()
        })
        .unwrap_or_default();
    let checked_ids: Vec<Id> = items
        .iter()
        .filter(|item| !item.in_today && checked.contains(&item.item_id))
        .map(|item| item.item_id.clone())
        .collect();
    let total = items.len();
    TemplateAppendView {
        template_id: template.map(|item| item.id.clone()).unwrap_or_default(),
        items,
        count_text: format!("已选 {} / {total}", checked_ids.len()),
        can_append: !checked_ids.is_empty(),
        checked_ids,
    }
}

/// 按模板里「已选且今日没有同名」生成默认勾选集合。
pub fn default_checked(template: &TemplateData, today: &[TaskItem]) -> BTreeSet<Id> {
    let titles: BTreeSet<String> = today.iter().map(|item| item.title.clone()).collect();
    template
        .items
        .iter()
        .filter(|item| !titles.contains(&item.title))
        .map(|item| item.id.clone())
        .collect()
}

/// 读取一个共享域的原始 JSON；未初始化时返回 `None`。
pub fn domain_value(app: &AppHandle, domain: Domain) -> Option<Value> {
    let manager = app.try_state::<Mutex<AppState>>()?;
    let guard = state::lock(&manager);
    let data = guard.store.data()?;
    Some(match domain {
        Domain::Templates => data.templates.clone(),
        Domain::Board => data.board.clone(),
        Domain::Today => data.today.clone(),
    })
}

/// 修改共享数据并提交：版本号自增、只落盘变化的域、广播 `data://changed`。
///
/// 读取、修改与提交都在同一把状态锁里完成，调用方拿不到「读到旧快照、稍后提交
/// 覆盖别人改动」的窗口；落盘失败时 [`ui::finish`] 已把内存中的提交广播出去，
/// 这里仍然返回错误，保证「报错即调用方知道没落盘」。
///
/// # Errors
/// 数据未初始化、版本冲突或落盘失败时返回 [`CommandError`]。
pub fn update_shared<T>(
    app: &AppHandle,
    apply: impl FnOnce(&mut SharedData) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let manager = app.state::<Mutex<AppState>>();
    let (result, changed) = {
        let mut guard = state::lock(&manager);
        let mut data = guard
            .store
            .data()
            .cloned()
            .ok_or_else(|| CommandError::from(not_initialized()))?;
        let result = apply(&mut data)?;
        let base = guard.store.snapshot().revision;
        let (_, changed) = guard.store.commit(base, data)?;
        (result, changed)
    };
    ui::finish(app, &changed)?;
    Ok(result)
}

/// 修改一个共享域并提交；域内数据的解析与写回由调用方在闭包里完成。
///
/// # Errors
/// 数据未初始化、格式不对、版本冲突或落盘失败时返回 [`CommandError`]。
pub fn update_domain<T>(
    app: &AppHandle,
    domain: Domain,
    apply: impl FnOnce(&mut Value) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    update_shared(app, |data| apply(domain.slot(data)))
}

/// 推一条提示条；正文为空时省略。
pub fn toast(
    app: &AppHandle,
    kind: Option<ToastKind>,
    title: impl Into<String>,
    body: impl Into<String>,
) {
    let body = body.into();
    engine::push_toast(
        app,
        ToastConfig {
            kind,
            title: title.into(),
            body: (!body.is_empty()).then_some(body),
            sticky: None,
            action_label: None,
            action_act: None,
            action_args: None,
        },
    );
}

/// 找任务在扁平清单里的下标。
pub fn index_of(items: &[TaskItem], id: &Id) -> Option<usize> {
    items.iter().position(|item| &item.id == id)
}

/// 统计一条任务整棵子树里除自身以外的条数。
pub fn descendant_count(items: &[TaskItem], id: &Id) -> usize {
    let Some(index) = index_of(items, id) else {
        return 0;
    };
    let level = items[index].depth();
    let mut count = 0;
    let mut cursor = index + 1;
    while cursor < items.len() && items[cursor].depth() > level {
        count += 1;
        cursor += 1;
    }
    count
}

/// 查询任务层级。
pub fn level_of(items: &[TaskItem], id: &Id) -> Option<u8> {
    index_of(items, id).map(|index| items[index].depth())
}
