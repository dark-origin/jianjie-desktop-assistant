//! 计划看板命令：分组管理、任务编辑与 Markdown 导入导出。
//!
//! 分组与任务的结构在 [`super::task_shared`] 里与前端对齐；勾选连带、层级调整、
//! 删除级联交给 [`crate::domain::task_tree`]，导入导出交给 [`crate::domain::markdown`]。

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::AppHandle;

use crate::app::commands::task_shared::{
    self, BoardData, BoardView, Domain, GroupRow, LaneCategory, LaneData, TaskItem,
};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::markdown;
use crate::domain::model::{CommandError, Id, ToastKind};
use crate::domain::task_tree::{
    self, Category, LANE_COLORS, MAX_CATEGORIES, UNCATEGORIZED_ID, ensure_category_capacity,
    normalize_category_name, validate_lane_color,
};

/// 看板的界面状态：分组管理草稿与导入方式。
#[derive(Debug)]
struct BoardUi {
    /// 分组管理弹窗的草稿行。
    group_draft: Vec<GroupRow>,
    /// 导入方式是否为追加。
    append_mode: bool,
}

impl BoardUi {
    /// 空状态：没有草稿，默认覆盖导入。
    const fn new() -> Self {
        Self {
            group_draft: Vec::new(),
            append_mode: false,
        }
    }
}

/// 进程内看板界面状态。
static UI: Mutex<BoardUi> = Mutex::new(BoardUi::new());

/// 分组管理弹窗里的一行草稿（类别管理共用同一套结构）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    /// 类别 id。
    pub id: Id,
    /// 名称输入值。
    pub name: String,
    /// 配色。
    pub color: String,
}

/// 类别管理弹窗里的草稿状态。
#[derive(Debug, Default, Clone)]
struct CategoryDraft {
    /// 类别管理草稿行。
    rows: Vec<CategoryRow>,
}

/// 进程内类别草稿状态。
static CATEGORY_DRAFT: Mutex<CategoryDraft> = Mutex::new(CategoryDraft { rows: Vec::new() });

/// 读取类别草稿状态。
fn category_draft() -> std::sync::MutexGuard<'static, CategoryDraft> {
    CATEGORY_DRAFT.lock().unwrap_or_else(|poison| {
        eprintln!("[board] CategoryDraft 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 读取界面状态。
fn ui() -> std::sync::MutexGuard<'static, BoardUi> {
    UI.lock().unwrap_or_else(|poison| {
        eprintln!("[board] BoardUi 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 读取看板；数据未初始化时返回默认结构。
fn load_board(app: &AppHandle) -> Result<BoardData, CommandError> {
    match task_shared::domain_value(app, Domain::Board) {
        None => Ok(BoardData::default()),
        Some(value) => Ok(task_shared::parse_board(&value)?),
    }
}

/// 看板结构序列化成共享域 JSON。
fn board_payload(board: &BoardData) -> Result<Value, CommandError> {
    serde_json::to_value(board).map_err(|err| {
        eprintln!(
            "[board] 序列化看板数据失败 lanes={}：{err}",
            board.lanes.len()
        );
        CommandError::from(task_shared::invalid_payload(&err.to_string()))
    })
}

/// 在状态锁内读取看板、执行改动并写回，再去落盘与广播。
///
/// 读取与提交在同一把锁里，两个窗口不会各自读到旧看板、后提交的覆盖前一个；
/// 闭包内不能弹提示条（提示条要再拿一次状态锁），结果交给外层处理。
fn edit_board<T>(
    app: &AppHandle,
    apply: impl FnOnce(&mut BoardData) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    task_shared::update_domain(app, Domain::Board, |value| {
        let mut board = task_shared::parse_board(value)?;
        let out = apply(&mut board)?;
        // 任务时间戳统一在看板提交前补齐：新建任务补创建时间，勾选完成补完成时间，
        // 取消完成清掉完成时间。旧存档缺字段时也在这一固定点补全。
        let now = engine::now_ms();
        for lane in &mut board.lanes {
            task_shared::stamp_times(&mut lane.tasks, now);
        }
        *value = board_payload(&board)?;
        Ok(out)
    })
}

/// 删除分组的两种结局：分组不在、已删除。
enum LaneDelete {
    /// 分组不存在，界面保持原样。
    Missing,
    /// 已删除，带上分组名称用于提示。
    Deleted(String),
}

/// 把视图与附加字段合成命令返回值。
fn with_extras(view: &BoardView, extras: Value) -> Result<Value, CommandError> {
    let mut base = serde_json::to_value(view).map_err(|err| {
        eprintln!("[board] 序列化看板视图失败：{err}");
        CommandError::from(task_shared::invalid_payload(&err.to_string()))
    })?;
    if let (Some(map), Value::Object(extra)) = (base.as_object_mut(), extras) {
        map.extend(extra);
    }
    Ok(base)
}

/// 只读快照：不发事件，避免无谓重渲染。
fn snapshot(app: &AppHandle, extras: Value) -> Result<Value, CommandError> {
    let board = load_board(app)?;
    with_extras(&task_shared::board_view(&board), extras)
}

/// 拼装视图、广播任务树事件并返回。
fn publish(app: &AppHandle, extras: Value) -> Result<Value, CommandError> {
    let board = load_board(app)?;
    let payload = with_extras(&task_shared::board_view(&board), extras)?;
    engine::broadcast(app, events::TASK_TREE_CHANGED, &payload);
    Ok(payload)
}

/// 分组管理草稿的副本。
fn draft_copy() -> Vec<GroupRow> {
    ui().group_draft.clone()
}

/// 把草稿放进返回值。
fn draft_extras() -> Value {
    json!({ "groupDraft": draft_copy() })
}

/// 导入方式对应的字符串。
fn mode_text(append: bool) -> &'static str {
    if append { "append" } else { "replace" }
}

/// 找任务所在的分组下标：优先用调用方给的分组，否则全盘搜索。
fn lane_of_task(board: &BoardData, lane_id: Option<&Id>, task_id: &Id) -> Option<usize> {
    if let Some(lane_id) = lane_id
        && let Some(index) = board.lanes.iter().position(|lane| {
            &lane.id == lane_id && task_shared::index_of(&lane.tasks, task_id).is_some()
        })
    {
        return Some(index);
    }
    board
        .lanes
        .iter()
        .position(|lane| task_shared::index_of(&lane.tasks, task_id).is_some())
}

/// 对分组里的任务执行一次嵌套规则改写，返回规则函数的结果。
fn rewrite_tasks<T>(
    lane: &mut LaneData,
    apply: impl FnOnce(&mut Vec<task_tree::TaskNode>) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let extras = task_shared::extras_of(&lane.tasks);
    rewrite_tasks_with(lane, extras, apply)
}

/// 用调用方给定的附加字段表改写分组任务。
///
/// 跨分组移动时目标组的字段表要含搬过来的子树字段，所以把字段来源从
/// 「本组现有任务」提升成参数；本组内部改写仍走 [`rewrite_tasks`]。
fn rewrite_tasks_with<T>(
    lane: &mut LaneData,
    extras: std::collections::HashMap<Id, serde_json::Map<String, Value>>,
    apply: impl FnOnce(&mut Vec<task_tree::TaskNode>) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let mut forest = task_shared::forest_of(&lane.tasks);
    let out = apply(&mut forest)?;
    lane.tasks = task_shared::flatten_with_extras(&forest, &extras);
    Ok(out)
}

/// 勾选或取消分组里的一条任务，整棵子树同步并重排。
///
/// # Errors
/// 任务不存在时返回 [`CommandError`]。
pub fn toggle_lane_task(lane: &mut LaneData, task_id: &Id) -> Result<(), CommandError> {
    rewrite_tasks(lane, |forest| {
        if task_tree::toggle_task(forest, task_id) {
            Ok(())
        } else {
            Err(CommandError::from(task_tree::task_not_found()))
        }
    })
}

/// 在分组任务下追加一条指定标题的子任务。
///
/// # Errors
/// 任务不存在或已到三级时返回 [`CommandError`]。
pub fn add_lane_task_child(
    lane: &mut LaneData,
    task_id: &Id,
    title: &str,
) -> Result<(), CommandError> {
    rewrite_tasks(lane, |forest| {
        task_tree::add_child(forest, task_id, task_shared::new_id("i"), title)?;
        Ok(())
    })
}

/// 把 Markdown 文本写回分组，按行顺序复用原任务 id 与附加字段。
pub fn apply_lane_markdown(lane: &mut LaneData, text: &str) {
    let previous = lane.tasks.clone();
    lane.tasks = task_shared::parse_markdown_items(text, &previous);
}

/// 执行导入：覆盖或追加，返回 `(分组数, 任务数)`；没有有效内容时返回 `None`。
///
/// `# 类别` 标题会重建类别列表与归属（需求 09 的 R09-27）；
/// 覆盖模式重置全部类别，追加模式只追加新分区里出现的类别。
pub fn import_board(board: &mut BoardData, text: &str, append: bool) -> Option<(usize, usize)> {
    let parsed = markdown::parse_board_sections(text, || task_shared::new_id("i"));
    if parsed.iter().all(|section| section.lanes.is_empty()) {
        return None;
    }
    let mut made: Vec<LaneData> = Vec::new();
    let mut assignments: Vec<LaneCategory> = Vec::new();
    let mut categories: Vec<Category> = Vec::new();
    for section in &parsed {
        // 导入的类别名按上限截断；追加模式下同名类别复用已有 id，避免重复。
        let category_id = section.category.as_ref().map(|name| {
            let name = normalize_category_name(name).unwrap_or_else(|_| name.clone());
            if append && let Some(existing) = board.categories.iter().find(|c| c.name == name) {
                return existing.id.clone();
            }
            if let Some(existing) = categories.iter().find(|c| c.name == name) {
                return existing.id.clone();
            }
            let id = task_shared::new_id("c");
            categories.push(Category {
                id: id.clone(),
                name,
                color: LANE_COLORS[categories.len() % LANE_COLORS.len()].to_string(),
                folded: false,
            });
            id
        });
        for (index, lane) in section.lanes.iter().enumerate() {
            let lane_id = task_shared::new_id("l");
            if let Some(category_id) = &category_id {
                assignments.push(LaneCategory {
                    lane_id: lane_id.clone(),
                    category_id: Some(category_id.clone()),
                });
            }
            made.push(LaneData {
                id: lane_id,
                name: lane.name.clone(),
                color: LANE_COLORS[index % LANE_COLORS.len()].to_string(),
                folded: false,
                mode: "card".into(),
                tasks: task_shared::flatten_forest(&lane.tasks),
            });
        }
    }
    let lanes = made.len();
    let tasks = made.iter().map(|lane| lane.tasks.len()).sum();
    if append {
        board.lanes.extend(made);
        board.assignments.extend(assignments);
        // 追加的类别去重后接入已有列表；超出上限时丢弃多出的类别，分组回落未分类。
        for category in categories {
            if board.categories.len() < MAX_CATEGORIES
                && !board.categories.iter().any(|c| c.id == category.id)
            {
                board.categories.push(category);
            }
        }
    } else {
        board.lanes = made;
        board.assignments = assignments;
        board.categories = categories;
    }
    board.tidy_assignments();
    Some((lanes, tasks))
}

/// 草稿行的名称规整：去首尾空白，空名称变「未命名分组」。
fn normalized_group_name(raw: &str) -> String {
    let name = raw.trim();
    if name.is_empty() {
        "未命名分组".to_string()
    } else {
        name.to_string()
    }
}

/// 保存分组管理：应用名称、配色与顺序，新分组落到末尾。
pub fn apply_group_draft(board: &mut BoardData, draft: &[GroupRow]) {
    let mut rebuilt = Vec::with_capacity(draft.len());
    for draft_row in draft {
        let name = normalized_group_name(&draft_row.name);
        let position = board.lanes.iter().position(|lane| lane.id == draft_row.id);
        match position {
            Some(index) => {
                let mut lane = board.lanes[index].clone();
                lane.name = name;
                lane.color = draft_row.color.clone();
                rebuilt.push(lane);
            }
            None => rebuilt.push(LaneData::empty(
                draft_row.id.clone(),
                name,
                draft_row.color.clone(),
            )),
        }
    }
    board.lanes = rebuilt;
    board.tidy_assignments();
}

/// 把一个分组移到单行里的指定位置，返回是否移动成功。
pub fn move_lane(board: &mut BoardData, id: &Id, index: f64) -> bool {
    let Some(position) = board.lanes.iter().position(|lane| lane.id == *id) else {
        return false;
    };
    let lane = board.lanes.remove(position);
    let insert_at = (index.round().max(0.0) as usize).min(board.lanes.len());
    board.lanes.insert(insert_at, lane);
    true
}

/// 跨分组移动任务的三种结局。
///
/// `Unchanged` 供组内拖动复用：摘出再放回后清单逐字相同，视为原地不动。
#[derive(Debug, PartialEq)]
pub enum MovedTask {
    /// 已移动；带任务标题与目标分组名，供提示条使用。
    Moved { title: String, target: String },
    /// 源分组与目标分组相同，不改动任何数据。
    SameLane,
    /// 分组或任务不存在，不改动任何数据。
    Missing,
    /// 落点就是原位置，不改动任何数据。
    Unchanged,
}

/// 把一条任务连同它的整棵子树移到另一个分组的指定位置。
///
/// 被拖任务成为目标分组的一级任务，子树层级整体平移，完成状态与相对顺序保持不变；
/// 附加字段按任务 id 随子树迁移，不依赖目标分组原有的字段表。
///
/// 子树高度在改写任何数据之前先校验，函数自身不会留下半成品状态。
///
/// # Errors
/// 子树层数超过三级上限时返回 `task-depth-limit`。
pub fn move_task_between_lanes(
    board: &mut BoardData,
    from_lane: &Id,
    task_id: &Id,
    to_lane: &Id,
    index: usize,
) -> Result<MovedTask, CommandError> {
    if from_lane == to_lane {
        return Ok(MovedTask::SameLane);
    }
    let Some(from_index) = board.lanes.iter().position(|lane| lane.id == *from_lane) else {
        return Ok(MovedTask::Missing);
    };
    let Some(to_index) = board.lanes.iter().position(|lane| lane.id == *to_lane) else {
        return Ok(MovedTask::Missing);
    };
    if task_shared::index_of(&board.lanes[from_index].tasks, task_id).is_none() {
        return Ok(MovedTask::Missing);
    }
    // 防御性校验：`forest_of` 已把层级夹到三级，正常数据走不到这里；
    // 保留是为了在任何改写之前失败，函数自身不依赖调用方回滚。
    let probe = task_shared::forest_of(&board.lanes[from_index].tasks);
    let Some(node) = task_tree::find_task(&probe, task_id) else {
        return Ok(MovedTask::Missing);
    };
    if node.subtree_depth() > task_tree::MAX_TASK_DEPTH {
        return Err(CommandError::from(DomainError::new(
            task_tree::ERR_TASK_DEPTH_LIMIT,
            format!("任务最多 {} 级", task_tree::MAX_TASK_DEPTH),
        )));
    }
    let source_extras = task_shared::extras_of(&board.lanes[from_index].tasks);

    // 摘出子树，同时把子树各节点的附加字段按 id 收出来，随后带到目标分组。
    let (subtree, carried) = rewrite_tasks(&mut board.lanes[from_index], |forest| {
        let subtree = task_tree::take_subtree(forest, task_id)
            .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
        let carried: std::collections::HashMap<Id, serde_json::Map<String, Value>> =
            task_shared::flatten_forest(std::slice::from_ref(&subtree))
                .into_iter()
                .filter_map(|item| {
                    source_extras
                        .get(&item.id)
                        .map(|extra| (item.id, extra.clone()))
                })
                .collect();
        Ok((subtree, carried))
    })?;
    let title = subtree.title.clone();

    let mut target_extras = task_shared::extras_of(&board.lanes[to_index].tasks);
    target_extras.extend(carried);
    let target_name = board.lanes[to_index].name.clone();
    rewrite_tasks_with(&mut board.lanes[to_index], target_extras, |forest| {
        task_tree::place_as_root(forest, subtree, index)?;
        Ok(())
    })?;

    Ok(MovedTask::Moved {
        title,
        target: target_name,
    })
}

/// 在同一分组内把一条任务（含子树）拖到锚点行前/后，层级跟随锚点行。
///
/// anchor 的子树若在被拖子树内（拖到自己身上）视为无效，不改数据；
/// 层级与子树高度超出三级上限时返回 `task-depth-limit`；落点就是原位置时返回
/// [`MovedTask::Unchanged`]。附加字段在同一分组内天然保留，走普通 [`rewrite_tasks`]。
///
/// # Errors
/// 子树层数超限时返回 `task-depth-limit`。
pub fn reorder_task_in_lane(
    board: &mut BoardData,
    lane_id: &Id,
    task_id: &Id,
    anchor_id: &Id,
    before: bool,
    level: u8,
) -> Result<MovedTask, CommandError> {
    let Some(index) = board.lanes.iter().position(|lane| lane.id == *lane_id) else {
        return Ok(MovedTask::Missing);
    };
    let lane = &mut board.lanes[index];
    if task_shared::index_of(&lane.tasks, task_id).is_none()
        || task_shared::index_of(&lane.tasks, anchor_id).is_none()
        || task_id == anchor_id
    {
        return Ok(MovedTask::Missing);
    }

    // 防御性校验在改写前完成：拖到自己子树内、层级超限都不动数据。
    let probe = task_shared::forest_of(&lane.tasks);
    let Some(node) = task_tree::find_task(&probe, task_id) else {
        return Ok(MovedTask::Missing);
    };
    if task_tree::find_task(std::slice::from_ref(node), anchor_id).is_some() {
        return Ok(MovedTask::Missing);
    }
    if node.subtree_depth() + level.clamp(1, task_tree::MAX_TASK_DEPTH) - 1
        > task_tree::MAX_TASK_DEPTH
    {
        return Err(CommandError::from(DomainError::new(
            task_tree::ERR_TASK_DEPTH_LIMIT,
            format!("任务最多 {} 级", task_tree::MAX_TASK_DEPTH),
        )));
    }

    let title = node.title.clone();
    let target_name = lane.name.clone();
    let before_tasks = lane.tasks.clone();
    rewrite_tasks(lane, |forest| {
        let subtree = task_tree::take_subtree(forest, task_id)
            .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
        task_tree::place_beside(forest, subtree, anchor_id, before, level)?;
        Ok(())
    })?;
    if lane.tasks == before_tasks {
        return Ok(MovedTask::Unchanged);
    }
    Ok(MovedTask::Moved {
        title,
        target: target_name,
    })
}

/// 读取整个看板。
#[tauri::command]
pub fn board_get(app: AppHandle) -> Result<Value, CommandError> {
    snapshot(&app, json!({}))
}

/// 折叠或展开「标题只显示一行」：只影响卡片视图的标题高度。
#[tauri::command]
pub fn board_fold_title(app: AppHandle) -> Result<Value, CommandError> {
    edit_board(&app, |board| {
        board.fold_title = !board.fold_title;
        Ok(())
    })?;
    publish(&app, json!({}))
}

/// 按分组 id 移除分组及其全部任务；允许删掉最后一个分组，看板可为空。
///
/// 命令层（`lane_del`、`group_del`）与本测试共用的删除入口，便于断言守卫已移除。
pub fn remove_lane_by_id(board: &mut BoardData, id: &Id) -> Option<String> {
    let position = board.lanes.iter().position(|lane| lane.id == *id)?;
    board.assignments.retain(|item| &item.lane_id != id);
    Some(board.lanes.remove(position).name)
}

/// 删除分组；删掉最后一个分组同样放行，看板可为空。
#[tauri::command]
pub fn lane_del(app: AppHandle, id: String) -> Result<Value, CommandError> {
    let outcome = edit_board(&app, |board| {
        Ok(remove_lane_by_id(board, &id)
            .map(LaneDelete::Deleted)
            .unwrap_or(LaneDelete::Missing))
    })?;
    match outcome {
        LaneDelete::Missing => snapshot(&app, json!({})),
        LaneDelete::Deleted(name) => {
            task_shared::toast(&app, None, "分组已删除", name);
            publish(&app, json!({}))
        }
    }
}

/// 折叠或展开分组。
#[tauri::command]
pub fn lane_fold(app: AppHandle, id: String) -> Result<Value, CommandError> {
    let found = edit_board(&app, |board| {
        let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == id) else {
            return Ok(false);
        };
        lane.folded = !lane.folded;
        Ok(true)
    });
    found.and_then(|found| {
        if found {
            publish(&app, json!({}))
        } else {
            snapshot(&app, json!({}))
        }
    })
}

/// 卡片视图与 Markdown 视图互切。
#[tauri::command]
pub fn lane_mode(app: AppHandle, id: String) -> Result<Value, CommandError> {
    let found = edit_board(&app, |board| {
        let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == id) else {
            return Ok(false);
        };
        lane.mode = if lane.mode == "md" { "card" } else { "md" }.to_string();
        Ok(true)
    });
    found.and_then(|found| {
        if found {
            publish(&app, json!({}))
        } else {
            snapshot(&app, json!({}))
        }
    })
}

/// 调整分组宽度，夹在 240–600 像素之间。
#[tauri::command]
pub fn lane_resize(app: AppHandle, width: f64) -> Result<Value, CommandError> {
    let width = width.round().clamp(
        f64::from(task_shared::MIN_LANE_WIDTH),
        f64::from(task_shared::MAX_LANE_WIDTH),
    );
    edit_board(&app, |board| {
        board.lane_width = width as u32;
        Ok(())
    })?;
    publish(&app, json!({}))
}

/// 切换「隐藏已完成」：只影响卡片视图的显示，任务数据与计数不变。
#[tauri::command]
pub fn board_hide_done(app: AppHandle) -> Result<Value, CommandError> {
    edit_board(&app, |board| {
        board.hide_done = !board.hide_done;
        Ok(())
    })?;
    publish(&app, json!({}))
}

/// 拖动换位：把分组放到单行里的指定位置。
#[tauri::command]
pub fn lane_move(app: AppHandle, id: String, index: f64) -> Result<Value, CommandError> {
    let moved = edit_board(&app, |board| Ok(move_lane(board, &id, index)))?;
    if !moved {
        return snapshot(&app, json!({}));
    }
    publish(&app, json!({}))
}

/// 分组顶部快速输入：非空标题插到本组最前。
#[tauri::command]
pub fn lane_task_add(
    app: AppHandle,
    lane_id: String,
    title: String,
) -> Result<Value, CommandError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return snapshot(&app, json!({}));
    }
    let title = task_tree::normalize_quick_title(trimmed)?;
    let inserted = edit_board(&app, |board| {
        let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == lane_id) else {
            return Ok(None);
        };
        lane.tasks.insert(
            0,
            TaskItem::new(task_shared::new_id("i"), title.clone(), 1, false),
        );
        Ok(Some(lane.name.clone()))
    })?;
    let Some(_lane_name) = inserted else {
        return snapshot(&app, json!({}));
    };
    publish(&app, json!({}))
}

/// 勾选或取消任务，整棵子树同步并重排。
#[tauri::command]
pub fn todo_toggle(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: String,
) -> Result<Value, CommandError> {
    let toggled = edit_board(&app, |board| {
        let Some(index) = lane_of_task(board, lane_id.as_ref(), &task_id) else {
            return Ok(false);
        };
        toggle_lane_task(&mut board.lanes[index], &task_id)?;
        Ok(true)
    })?;
    if !toggled {
        return snapshot(&app, json!({}));
    }
    publish(&app, json!({}))
}

/// 打开编辑弹窗：不改数据。
#[tauri::command]
pub fn todo_edit(app: AppHandle) -> Result<Value, CommandError> {
    snapshot(&app, json!({}))
}

/// 删除任务及其子树。
#[tauri::command]
pub fn todo_delete(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: String,
) -> Result<Value, CommandError> {
    delete_task(&app, lane_id.as_ref(), &task_id)
}

/// 调整层级，整棵子树跟随；提示新层级。
#[tauri::command]
pub fn todo_level(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: String,
    delta: f64,
) -> Result<Value, CommandError> {
    let delta = delta.round() as i8;
    let level = edit_board(&app, |board| {
        let Some(index) = lane_of_task(board, lane_id.as_ref(), &task_id) else {
            return Ok(None);
        };
        let level = {
            let lane = &mut board.lanes[index];
            rewrite_tasks(lane, |forest| {
                Ok(task_tree::set_level(forest, &task_id, delta)?.depth())
            })?
        };
        Ok(Some(level))
    })?;
    let Some(_level) = level else {
        return snapshot(&app, json!({}));
    };
    publish(&app, json!({}))
}

/// 在指定任务下添加一条子任务；三级任务由领域规则拒绝。
#[tauri::command]
pub fn todo_child(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: String,
    title: String,
) -> Result<Value, CommandError> {
    let title = task_tree::normalize_task_title(&title)?;
    let added = edit_board(&app, |board| {
        let Some(index) = lane_of_task(board, lane_id.as_ref(), &task_id) else {
            return Ok(None);
        };
        let lane = &mut board.lanes[index];
        add_lane_task_child(lane, &task_id, &title)?;
        Ok(Some(lane.name.clone()))
    })?;
    let Some(_lane_name) = added else {
        eprintln!("[board] 新增子任务失败：未找到任务 taskId={task_id} laneId={lane_id:?}");
        return snapshot(&app, json!({}));
    };
    publish(&app, json!({}))
}

/// 把任务连同整棵子树移到另一个分组的指定位置；同组或找不到时静默返回。
#[tauri::command]
pub fn todo_move(
    app: AppHandle,
    from_lane: String,
    task_id: String,
    to_lane: String,
    index: f64,
) -> Result<Value, CommandError> {
    // 先只读判定：同组、分组缺失、任务不在源组都是常见空操作（同组拖动每次都会发生），
    // 不该为此走一次提交——`commit` 会无条件自增版本号。
    let board = load_board(&app)?;
    let movable = from_lane != to_lane
        && board.lanes.iter().any(|lane| lane.id == to_lane)
        && board
            .lanes
            .iter()
            .find(|lane| lane.id == from_lane)
            .is_some_and(|lane| task_shared::index_of(&lane.tasks, &task_id).is_some());
    if !movable {
        return snapshot(&app, json!({}));
    }

    let index = index.round().max(0.0) as usize;
    let outcome = edit_board(&app, |board| {
        move_task_between_lanes(board, &from_lane, &task_id, &to_lane, index)
    })?;
    match outcome {
        MovedTask::Moved { .. } => {
            publish(&app, json!({}))
        }
        MovedTask::SameLane | MovedTask::Missing | MovedTask::Unchanged => {
            snapshot(&app, json!({}))
        }
    }
}

/// 组内拖动：把任务放到锚点行前/后，层级跟随锚点行；无效落点静默返回。
#[tauri::command]
pub fn todo_reorder(
    app: AppHandle,
    lane_id: String,
    task_id: String,
    anchor_id: String,
    before: bool,
    level: f64,
) -> Result<Value, CommandError> {
    // 先只读判定：同组拖到自己身上、分组或任务缺失是常见空操作，不为此走一次提交。
    let board = load_board(&app)?;
    let valid = board
        .lanes
        .iter()
        .find(|lane| lane.id == lane_id)
        .is_some_and(|lane| {
            task_shared::index_of(&lane.tasks, &task_id).is_some()
                && task_shared::index_of(&lane.tasks, &anchor_id).is_some()
                && task_id != anchor_id
        });
    if !valid {
        return snapshot(&app, json!({}));
    }

    let level = level.round().clamp(1.0, 3.0) as u8;
    let outcome = edit_board(&app, |board| {
        reorder_task_in_lane(board, &lane_id, &task_id, &anchor_id, before, level)
    })?;
    match outcome {
        MovedTask::Moved { .. } => {
            publish(&app, json!({}))
        }
        MovedTask::SameLane | MovedTask::Missing | MovedTask::Unchanged => {
            snapshot(&app, json!({}))
        }
    }
}

/// 检查任务标题：判断是否含换行符或 Markdown 标记，并返回清洗后的标题。
///
/// 只做检查与文本返回，不改看板数据；界面拿 `hasIssue` 决定要不要显示红色提示，
/// 拿 `cleaned` 供需要时参考（当前弹窗的「合规」按钮只去回车，不依赖它）。
#[tauri::command]
pub fn task_title_check(title: String) -> Value {
    let inspected = task_tree::inspect_task_title(&title);
    json!({
        "hasIssue": inspected.has_issue,
        "cleaned": inspected.cleaned,
        "message": inspected.message,
    })
}

/// 保存任务标题；标题为空时返回失败，界面保持弹窗打开。
#[tauri::command]
pub fn task_save(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: Option<String>,
    title: String,
) -> Result<Value, CommandError> {
    let title = task_tree::normalize_task_title(&title)?;
    let first_line = title.lines().next().unwrap_or("").to_string();
    let done = edit_board(&app, |board| {
        match task_id.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => {
                let id = id.to_string();
                let Some(index) = lane_of_task(board, lane_id.as_ref(), &id) else {
                    return Ok(None);
                };
                rewrite_tasks(&mut board.lanes[index], |forest| {
                    task_tree::rename_task(forest, &id, &title)?;
                    Ok(())
                })?;
                Ok(Some(true))
            }
            None => {
                let Some(lane_id) = lane_id.as_ref() else {
                    return Ok(None);
                };
                let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == *lane_id) else {
                    return Ok(None);
                };
                lane.tasks
                    .push(TaskItem::new(task_shared::new_id("i"), title, 1, false));
                Ok(Some(false))
            }
        }
    })?;
    match done {
        None => snapshot(&app, json!({})),
        Some(renamed) => {
            let (headline, body) = if renamed {
                ("任务已更新", first_line)
            } else {
                ("任务已新增", first_line)
            };
            task_shared::toast(&app, None, headline, body);
            publish(&app, json!({}))
        }
    }
}

/// 编辑弹窗里的删除，与卡片删除同一套规则。
#[tauri::command]
pub fn task_delete(
    app: AppHandle,
    lane_id: Option<String>,
    task_id: String,
) -> Result<Value, CommandError> {
    delete_task(&app, lane_id.as_ref(), &task_id)
}

/// 打开分组管理：把当前分组拷进弹窗草稿。
#[tauri::command]
pub fn group_open(app: AppHandle) -> Result<Value, CommandError> {
    let board = load_board(&app)?;
    let draft: Vec<GroupRow> = board
        .lanes
        .iter()
        .map(|lane| GroupRow {
            id: lane.id.clone(),
            name: lane.name.clone(),
            color: lane.color.clone(),
        })
        .collect();
    ui().group_draft = draft;
    snapshot(&app, draft_extras())
}

/// 分组管理里新增一行草稿。
#[tauri::command]
pub fn group_add(app: AppHandle) -> Result<Value, CommandError> {
    let mut state = ui();
    let index = state.group_draft.len();
    state.group_draft.push(GroupRow {
        id: task_shared::new_id("g"),
        name: "新分组".into(),
        color: LANE_COLORS[index % LANE_COLORS.len()].to_string(),
    });
    drop(state);
    snapshot(&app, draft_extras())
}

/// 草稿行上移。
#[tauri::command]
pub fn group_up(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    {
        let mut state = ui();
        if index > 0 && index < state.group_draft.len() {
            state.group_draft.swap(index - 1, index);
        }
    }
    snapshot(&app, draft_extras())
}

/// 草稿行下移。
#[tauri::command]
pub fn group_down(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    {
        let mut state = ui();
        if index + 1 < state.group_draft.len() {
            state.group_draft.swap(index, index + 1);
        }
    }
    snapshot(&app, draft_extras())
}

/// 更换草稿行的配色。
#[tauri::command]
pub fn group_color(app: AppHandle, index: f64, color: String) -> Result<Value, CommandError> {
    task_tree::validate_lane_color(&color)?;
    let index = index.round().max(0.0) as usize;
    {
        let mut state = ui();
        if let Some(row) = state.group_draft.get_mut(index) {
            row.color = color;
        }
    }
    snapshot(&app, draft_extras())
}

/// 修改草稿行的名称。
#[tauri::command]
pub fn group_name(app: AppHandle, index: f64, name: String) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    {
        let mut state = ui();
        if let Some(row) = state.group_draft.get_mut(index) {
            row.name = name;
        }
    }
    snapshot(&app, draft_extras())
}

/// 删除草稿行；对应分组随之删除。允许删掉最后一个分组，看板可为空。
#[tauri::command]
pub fn group_del(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    let len = ui().group_draft.len();
    if index >= len {
        return snapshot(&app, draft_extras());
    }
    let row = ui().group_draft.remove(index);
    edit_board(&app, |board| {
        remove_lane_by_id(board, &row.id);
        Ok(())
    })?;
    task_shared::toast(&app, None, "已删除分组", row.name);
    publish(&app, draft_extras())
}

/// 保存分组管理：应用名称、配色与顺序。草稿为空同样应用，看板可为空。
#[tauri::command]
pub fn group_save(app: AppHandle) -> Result<Value, CommandError> {
    let draft = ui().group_draft.clone();
    edit_board(&app, |board| {
        apply_group_draft(board, &draft);
        Ok(())
    })?;
    publish(&app, draft_extras())
}

/// 打开导入弹窗：默认覆盖当前看板。
#[tauri::command]
pub fn board_import(app: AppHandle) -> Result<Value, CommandError> {
    snapshot(
        &app,
        json!({ "mdImport": { "text": "", "mode": "replace" } }),
    )
}

/// 切换导入方式，或把分组文本写回任务。
#[tauri::command]
pub fn md_mode(
    app: AppHandle,
    lane_id: Option<String>,
    mode: Option<String>,
    text: Option<String>,
) -> Result<Value, CommandError> {
    if let Some(lane_id) = lane_id.filter(|id| !id.is_empty()) {
        let text = text.unwrap_or_default();
        let found = edit_board(&app, |board| {
            let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == lane_id) else {
                return Ok(false);
            };
            apply_lane_markdown(lane, &text);
            Ok(true)
        })?;
        if !found {
            return snapshot(&app, json!({}));
        }
        return publish(&app, json!({}));
    }
    let append = mode.as_deref() == Some("append");
    ui().append_mode = append;
    snapshot(&app, json!({ "mdMode": mode_text(append) }))
}

/// 执行导入：覆盖或追加。
#[tauri::command]
pub fn md_import_run(
    app: AppHandle,
    text: String,
    mode: Option<String>,
) -> Result<Value, CommandError> {
    let append = mode.as_deref() == Some("append");
    let made = edit_board(&app, |board| Ok(import_board(board, &text, append)))?;
    let Some((lanes, tasks)) = made else {
        task_shared::toast(
            &app,
            Some(ToastKind::Warn),
            "没有可导入的任务",
            "请粘贴包含 “- [ ] 任务” 的 Markdown 文本。",
        );
        return snapshot(&app, json!({}));
    };
    task_shared::toast(
        &app,
        None,
        "导入完成",
        format!("{lanes} 个分组 · {tasks} 个任务"),
    );
    publish(&app, json!({}))
}

/// 导出整块看板为 Markdown；`include_done` 控制是否写出已完成任务，`copy` 为真时只提示已复制。
#[tauri::command]
pub fn board_export(
    app: AppHandle,
    copy: Option<bool>,
    include_done: Option<bool>,
) -> Result<Value, CommandError> {
    if copy == Some(true) {
        return snapshot(&app, json!({}));
    }
    let board = load_board(&app)?;
    let lanes: Vec<task_tree::Lane> = board.lanes.iter().map(LaneData::to_domain).collect();
    // 导出按类别分区：未分类分组的标题直接跟在文档标题后面（需求 09 的 R09-27）。
    let mut sections: Vec<(Option<String>, Vec<task_tree::Lane>)> = board
        .categories
        .iter()
        .map(|category| {
            let owned: Vec<task_tree::Lane> = board
                .lanes
                .iter()
                .filter(|lane| board.category_of_lane(&lane.id) == Some(&category.id))
                .map(LaneData::to_domain)
                .collect();
            (Some(category.name.clone()), owned)
        })
        .filter(|(_, lanes)| !lanes.is_empty())
        .collect();
    let loose: Vec<task_tree::Lane> = board
        .lanes
        .iter()
        .filter(|lane| board.category_of_lane(&lane.id).is_none())
        .map(LaneData::to_domain)
        .collect();
    if !loose.is_empty() {
        sections.push((None, loose));
    }
    let text = if board.categories.is_empty() {
        markdown::to_board_markdown_with_done(&lanes, include_done.unwrap_or(!board.hide_done))
    } else {
        markdown::to_board_markdown_sections(&sections, include_done.unwrap_or(!board.hide_done))
    };
    snapshot(&app, json!({ "exportText": text }))
}

/// 删除一条任务并提示带走了几条子任务。
fn delete_task(
    app: &AppHandle,
    lane_id: Option<&String>,
    task_id: &Id,
) -> Result<Value, CommandError> {
    let removed = edit_board(app, |board| {
        let Some(index) = lane_of_task(board, lane_id, task_id) else {
            return Ok(None);
        };
        let title = task_shared::index_of(&board.lanes[index].tasks, task_id)
            .map(|position| board.lanes[index].tasks[position].title.clone())
            .unwrap_or_default();
        rewrite_tasks(&mut board.lanes[index], |forest| {
            if task_tree::remove_task(forest, task_id) {
                Ok(())
            } else {
                Err(CommandError::from(task_tree::task_not_found()))
            }
        })?;
        Ok(Some(title))
    })?;
    let Some(title) = removed else {
        return snapshot(app, json!({}));
    };
    task_shared::toast(app, None, "任务已删除", title);
    publish(app, json!({}))
}

/// 类别草稿附加字段。
fn category_extras() -> Value {
    let rows = category_draft().rows.clone();
    json!({ "categoryDraft": rows })
}

/// 打开类别管理：把当前类别拷进弹窗草稿。
#[tauri::command]
pub fn category_open(app: AppHandle) -> Result<Value, CommandError> {
    let board = load_board(&app)?;
    let rows: Vec<CategoryRow> = board
        .categories
        .iter()
        .map(|category| CategoryRow {
            id: category.id.clone(),
            name: category.name.clone(),
            color: category.color.clone(),
        })
        .collect();
    category_draft().rows = rows;
    snapshot(&app, category_extras())
}

/// 类别管理里新增一行草稿；数量到上限时报错（需求 09 的 R09-22）。
#[tauri::command]
pub fn category_add(app: AppHandle) -> Result<Value, CommandError> {
    let mut draft = category_draft();
    ensure_category_capacity(draft.rows.len()).map_err(CommandError::from)?;
    let index = draft.rows.len();
    draft.rows.push(CategoryRow {
        id: task_shared::new_id("c"),
        name: "新类别".into(),
        color: LANE_COLORS[index % LANE_COLORS.len()].to_string(),
    });
    drop(draft);
    snapshot(&app, category_extras())
}

/// 草稿行上移。
#[tauri::command]
pub fn category_up(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    let mut draft = category_draft();
    if index > 0 && index < draft.rows.len() {
        draft.rows.swap(index - 1, index);
    }
    drop(draft);
    snapshot(&app, category_extras())
}

/// 草稿行下移。
#[tauri::command]
pub fn category_down(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    let mut draft = category_draft();
    if index + 1 < draft.rows.len() {
        draft.rows.swap(index, index + 1);
    }
    drop(draft);
    snapshot(&app, category_extras())
}

/// 更换草稿行配色。
#[tauri::command]
pub fn category_color(app: AppHandle, index: f64, color: String) -> Result<Value, CommandError> {
    validate_lane_color(&color).map_err(CommandError::from)?;
    let index = index.round().max(0.0) as usize;
    if let Some(row) = category_draft().rows.get_mut(index) {
        row.color = color;
    }
    snapshot(&app, category_extras())
}

/// 修改草稿行名称；超长截断到类别名上限，空串保存时按「未命名类别」处理。
#[tauri::command]
pub fn category_name(app: AppHandle, index: f64, name: String) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    if let Some(row) = category_draft().rows.get_mut(index) {
        row.name = name;
    }
    snapshot(&app, category_extras())
}

/// 删除草稿行：连同草稿一起移除归属，其下分组回落「未分类」（需求 09 的 R09-23）。
#[tauri::command]
pub fn category_del(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    let removed = {
        let mut draft = category_draft();
        if index >= draft.rows.len() {
            None
        } else {
            Some(draft.rows.remove(index))
        }
    };
    let Some(row) = removed else {
        return snapshot(&app, category_extras());
    };
    edit_board(&app, |board| {
        board.categories.retain(|category| category.id != row.id);
        for item in &mut board.assignments {
            if item.category_id.as_deref() == Some(row.id.as_str()) {
                item.category_id = None;
            }
        }
        Ok(())
    })?;
    task_shared::toast(
        &app,
        None,
        "已删除类别",
        format!("「{}」下的分组已归入未分类", row.name),
    );
    publish(&app, category_extras())
}

/// 保存类别管理：应用名称、配色与顺序；已删行同步移除归属（需求 09 的 R09-23）。
#[tauri::command]
pub fn category_save(app: AppHandle) -> Result<Value, CommandError> {
    let draft = category_draft().rows.clone();
    edit_board(&app, |board| {
        let mut rebuilt = Vec::with_capacity(draft.len());
        for (index, row) in draft.iter().enumerate() {
            // 空名称按「未命名类别」落库，与分组管理的口径一致。
            let name =
                normalize_category_name(&row.name).unwrap_or_else(|_| "未命名类别".to_string());
            let color = if row.color.is_empty() {
                LANE_COLORS[index % LANE_COLORS.len()].to_string()
            } else {
                row.color.clone()
            };
            match board.categories.iter_mut().find(|c| c.id == row.id) {
                Some(category) => {
                    category.name = name;
                    category.color = color;
                    rebuilt.push(category.id.clone());
                }
                None => {
                    let id = row.id.clone();
                    board.categories.push(Category {
                        id: id.clone(),
                        name,
                        color,
                        folded: false,
                    });
                    rebuilt.push(id);
                }
            }
        }
        // 按草稿顺序重排；被删掉的类别同步清掉归属。
        board.categories.sort_by_key(|c| {
            rebuilt
                .iter()
                .position(|id| id == &c.id)
                .unwrap_or(usize::MAX)
        });
        board.categories.retain(|c| rebuilt.contains(&c.id));
        for item in &mut board.assignments {
            if let Some(id) = &item.category_id
                && !board.categories.iter().any(|c| &c.id == id)
            {
                item.category_id = None;
            }
        }
        Ok(board.categories.len())
    })?;
    publish(&app, category_extras())
}

/// 把分组归入指定类别；类别 id 为空表示归入「未分类」（需求 09 的 R09-26）。
#[tauri::command]
pub fn lane_categorize(
    app: AppHandle,
    lane_id: String,
    category_id: Option<String>,
) -> Result<Value, CommandError> {
    let moved = edit_board(&app, |board| {
        if !board.lanes.iter().any(|lane| lane.id == lane_id) {
            return Ok(None);
        }
        let target = category_id.filter(|id| !id.is_empty() && id != UNCATEGORIZED_ID);
        board.assign_lane(&lane_id, target);
        let owner = board.category_of_lane(&lane_id).cloned();
        let name = board
            .categories
            .iter()
            .find(|category| Some(&category.id) == owner.as_ref())
            .map(|category| category.name.clone())
            .unwrap_or_else(|| "未分类".to_string());
        Ok(Some(name))
    })?;
    let Some(target_name) = moved else {
        return snapshot(&app, json!({}));
    };
    task_shared::toast(
        &app,
        None,
        "分组已移动",
        format!("已移动到「{target_name}」"),
    );
    publish(&app, json!({}))
}

/// 折叠或展开一个类别：只影响导航栏显示（需求 09 的 R09-25）。
#[tauri::command]
pub fn category_fold(app: AppHandle, id: String) -> Result<Value, CommandError> {
    let found = edit_board(&app, |board| {
        let Some(category) = board.categories.iter_mut().find(|c| c.id == id) else {
            return Ok(false);
        };
        category.folded = !category.folded;
        Ok(true)
    })?;
    if found {
        publish(&app, json!({}))
    } else {
        snapshot(&app, json!({}))
    }
}

/// 从分组标题右键菜单直接修改分组：名称、颜色与所属类别。
///
/// 名称与颜色分别校验；类别为空串表示归入「未分类」。
#[tauri::command]
pub fn lane_edit(
    app: AppHandle,
    id: String,
    name: Option<String>,
    color: Option<String>,
    category_id: Option<String>,
) -> Result<Value, CommandError> {
    let target = category_id
        .map(|cid| cid.trim().to_string())
        .filter(|cid| !cid.is_empty() && cid != UNCATEGORIZED_ID);
    if let Some(color) = &color {
        task_tree::validate_lane_color(color)?;
    }
    let edited = edit_board(&app, |board| {
        let Some(lane) = board.lanes.iter_mut().find(|lane| lane.id == id) else {
            return Ok(false);
        };
        if let Some(name) = &name {
            let normalized = task_tree::normalize_lane_name(name)
                .map_err(CommandError::from)?;
            lane.name = normalized;
        }
        if let Some(color) = &color {
            lane.color = color.clone();
        }
        if let Some(target) = &target {
            board.assign_lane(&id, Some(target.clone()));
        }
        Ok(true)
    });
    let edited = edited.unwrap_or(false);
    if !edited {
        return snapshot(&app, json!({}));
    }
    publish(&app, json!({}))
}

/// 拖动类别行调整顺序；目标下标按移除自身后的序列计算。
#[tauri::command]
pub fn category_move(app: AppHandle, id: String, index: f64) -> Result<Value, CommandError> {
    let moved = edit_board(&app, |board| {
        let Some(from) = board.categories.iter().position(|c| c.id == id) else {
            return Ok(false);
        };
        let category = board.categories.remove(from);
        let index = (index.round().max(0.0) as usize).min(board.categories.len());
        board.categories.insert(index, category);
        Ok(true)
    });
    if !moved.unwrap_or(false) {
        return snapshot(&app, json!({}));
    }
    publish(&app, json!({}))
}
