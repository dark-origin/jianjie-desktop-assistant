//! 计划看板命令：分组管理、任务编辑与 Markdown 导入导出。
//!
//! 分组与任务的结构在 [`super::task_shared`] 里与前端对齐；勾选连带、层级调整、
//! 删除级联交给 [`crate::domain::task_tree`]，导入导出交给 [`crate::domain::markdown`]。

use std::sync::Mutex;

use serde_json::{json, Value};
use tauri::AppHandle;

use crate::app::commands::task_shared::{
    self, BoardData, BoardView, Domain, GroupRow, LaneData, TaskItem,
};
use crate::app::{engine, events};
use crate::domain::markdown;
use crate::domain::model::{CommandError, Id, ToastKind};
use crate::domain::task_tree::{self, LANE_COLORS};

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

/// 读取界面状态。
fn ui() -> std::sync::MutexGuard<'static, BoardUi> {
    UI.lock().unwrap_or_else(|poison| poison.into_inner())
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
    serde_json::to_value(board)
        .map_err(|err| CommandError::from(task_shared::invalid_payload(&err.to_string())))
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
        *value = board_payload(&board)?;
        Ok(out)
    })
}

/// 删除分组的三种结局：分组不在、只剩一个分组、已删除。
enum LaneDelete {
    /// 分组不存在，界面保持原样。
    Missing,
    /// 只剩一个分组，拒绝删除并提示。
    Last,
    /// 已删除，带上分组名称用于提示。
    Deleted(String),
}

/// 把视图与附加字段合成命令返回值。
fn with_extras(view: &BoardView, extras: Value) -> Value {
    let mut base = serde_json::to_value(view).unwrap_or_else(|_| json!({}));
    if let (Some(map), Value::Object(extra)) = (base.as_object_mut(), extras) {
        map.extend(extra);
    }
    base
}

/// 只读快照：不发事件，避免无谓重渲染。
fn snapshot(app: &AppHandle, extras: Value) -> Result<Value, CommandError> {
    let board = load_board(app)?;
    Ok(with_extras(&task_shared::board_view(&board), extras))
}

/// 拼装视图、广播任务树事件并返回。
fn publish(app: &AppHandle, extras: Value) -> Result<Value, CommandError> {
    let board = load_board(app)?;
    let payload = with_extras(&task_shared::board_view(&board), extras);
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

/// 按行数把分组平均分配，多余的从前面的行开始多一个。
pub fn even_distribute(board: &mut BoardData) {
    let rows = board.row_count();
    let count = u32::try_from(board.lanes.len()).unwrap_or(0);
    let base = count / rows;
    let remainder = count % rows;
    let mut cursor = 0_u32;
    for row in 0..rows {
        let take = base + u32::from(row < remainder);
        for _ in 0..take {
            if let Some(lane) = board.lanes.get_mut(usize::try_from(cursor).unwrap_or(0)) {
                lane.row = row;
            }
            cursor += 1;
        }
    }
}

/// 找任务所在的分组下标：优先用调用方给的分组，否则全盘搜索。
fn lane_of_task(board: &BoardData, lane_id: Option<&Id>, task_id: &Id) -> Option<usize> {
    if let Some(lane_id) = lane_id
        && let Some(index) = board
            .lanes
            .iter()
            .position(|lane| &lane.id == lane_id && task_shared::index_of(&lane.tasks, task_id).is_some())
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

/// 在分组任务下追加一条「新子任务」。
///
/// # Errors
/// 任务不存在或已到三级时返回 [`CommandError`]。
pub fn add_lane_task_child(lane: &mut LaneData, task_id: &Id) -> Result<(), CommandError> {
    rewrite_tasks(lane, |forest| {
        task_tree::add_child(forest, task_id, task_shared::new_id("i"), "新子任务")?;
        Ok(())
    })
}

/// 把 Markdown 文本写回分组，按行顺序复用原任务 id 与附加字段。
pub fn apply_lane_markdown(lane: &mut LaneData, text: &str) {
    let previous = lane.tasks.clone();
    lane.tasks = task_shared::parse_markdown_items(text, &previous);
}

/// 执行导入：覆盖或追加，返回 `(分组数, 任务数)`；没有有效内容时返回 `None`。
pub fn import_board(board: &mut BoardData, text: &str, append: bool) -> Option<(usize, usize)> {
    let parsed = markdown::parse_board_markdown(text, || task_shared::new_id("i"));
    if parsed.is_empty() {
        return None;
    }
    let row = board.row_count().saturating_sub(1);
    let made: Vec<LaneData> = parsed
        .into_iter()
        .enumerate()
        .map(|(index, lane)| LaneData {
            id: task_shared::new_id("l"),
            name: lane.name,
            color: LANE_COLORS[index % LANE_COLORS.len()].to_string(),
            folded: false,
            row,
            mode: "card".into(),
            tasks: task_shared::flatten_forest(&lane.tasks),
        })
        .collect();
    let lanes = made.len();
    let tasks = made.iter().map(|lane| lane.tasks.len()).sum();
    if append {
        board.lanes.extend(made);
    } else {
        board.lanes = made;
        even_distribute(board);
    }
    Some((lanes, tasks))
}

/// 草稿行的名称规整：去空白、截 24 字，空名称变「未命名分组」。
fn normalized_group_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let name: String = trimmed.chars().take(task_tree::MAX_LANE_NAME_CHARS).collect();
    if name.is_empty() {
        "未命名分组".to_string()
    } else {
        name
    }
}

/// 保存分组管理：应用名称、配色与顺序，新分组落到最后一行。
pub fn apply_group_draft(board: &mut BoardData, draft: &[GroupRow]) {
    let mut rebuilt = Vec::with_capacity(draft.len());
    for row in draft {
        let name = normalized_group_name(&row.name);
        let position = board.lanes.iter().position(|lane| lane.id == row.id);
        match position {
            Some(index) => {
                let mut lane = board.lanes[index].clone();
                lane.name = name;
                lane.color = row.color.clone();
                rebuilt.push(lane);
            }
            None => rebuilt.push(LaneData::empty(
                row.id.clone(),
                name,
                row.color.clone(),
                board.row_count().saturating_sub(1),
            )),
        }
    }
    board.lanes = rebuilt;
}

/// 把一个分组移到目标行与列，返回是否移动成功。
pub fn move_lane(board: &mut BoardData, id: &Id, row: f64, index: f64) -> bool {
    let Some(position) = board.lanes.iter().position(|lane| lane.id == *id) else {
        return false;
    };
    let max_row = f64::from(board.row_count().saturating_sub(1));
    let target_row = row.round().clamp(0.0, max_row) as u32;
    let mut lane = board.lanes.remove(position);
    let peers: Vec<usize> = board
        .lanes
        .iter()
        .enumerate()
        .filter(|(_, peer)| peer.row == target_row)
        .map(|(index, _)| index)
        .collect();
    let insert_at = (index.round().max(0.0) as usize).min(peers.len());
    let anchor = peers.get(insert_at).copied();
    let last = peers.last().copied();
    lane.row = target_row;
    match (anchor, last) {
        (Some(at), _) => board.lanes.insert(at, lane),
        (None, Some(at)) => board.lanes.insert(at + 1, lane),
        (None, None) => board.lanes.push(lane),
    }
    true
}

/// 读取整个看板。
#[tauri::command]
pub fn board_get(app: AppHandle) -> Result<Value, CommandError> {
    snapshot(&app, json!({}))
}

/// 切换分组行数并按分组顺序平均分配。
#[tauri::command]
pub fn board_lines(app: AppHandle, n: f64) -> Result<Value, CommandError> {
    let lines = n.round().clamp(1.0, f64::from(task_shared::MAX_BOARD_LINES)) as u8;
    // 分组行数也是设置项（需求 R02-06）：草稿在界面态里，先更新再提交共享域，
    // 三份副本按保存语义一起对上，取消设置时才不会把刚改的行数又还原回去。
    {
        let mut settings_ui = crate::app::commands::ui::lock_ui();
        if let Some(draft) = settings_ui.config_draft.as_mut() {
            draft.board_lines = lines;
        }
    }
    task_shared::update_shared(&app, |data| {
        let mut board = task_shared::parse_board(&data.board)?;
        board.lines = lines;
        even_distribute(&mut board);
        data.board = board_payload(&board)?;
        data.config_saved.board_lines = lines;
        data.config_applied.board_lines = lines;
        Ok(())
    })?;
    publish(&app, json!({}))
}

/// 点「新增分组」：只返回默认配色，弹窗由界面打开。
#[tauri::command]
pub fn board_add_lane(app: AppHandle) -> Result<Value, CommandError> {
    let board = load_board(&app)?;
    let color = LANE_COLORS[board.lanes.len() % LANE_COLORS.len()];
    snapshot(&app, json!({ "laneDraft": { "color": color } }))
}

/// 创建分组；名称为空时返回失败，弹窗保持打开。
#[tauri::command]
pub fn lane_create(app: AppHandle, name: String, color: String) -> Result<Value, CommandError> {
    let name = match task_tree::normalize_lane_name(&name) {
        Ok(name) => name,
        Err(err) => {
            task_shared::toast(
                &app,
                Some(ToastKind::Warn),
                "先给分组起个名字",
                &err.message,
            );
            return Err(err.into());
        }
    };
    let total = edit_board(&app, |board| {
        let color = if color.trim().is_empty() {
            LANE_COLORS[board.lanes.len() % LANE_COLORS.len()].to_string()
        } else {
            color
        };
        task_tree::validate_lane_color(&color)?;
        let row = board.row_count().saturating_sub(1);
        board
            .lanes
            .push(LaneData::empty(task_shared::new_id("l"), &name, color, row));
        Ok(board.lanes.len())
    })?;
    task_shared::toast(&app, None, "分组已创建", format!("{name} · 共 {total} 个分组"));
    publish(&app, json!({}))
}

/// 删除分组；只剩一个时拒绝。
#[tauri::command]
pub fn lane_del(app: AppHandle, id: String) -> Result<Value, CommandError> {
    let outcome = edit_board(&app, |board| {
        let Some(position) = board.lanes.iter().position(|lane| lane.id == id) else {
            return Ok(LaneDelete::Missing);
        };
        if board.lanes.len() <= 1 {
            return Ok(LaneDelete::Last);
        }
        let lane = board.lanes.remove(position);
        Ok(LaneDelete::Deleted(lane.name))
    })?;
    match outcome {
        LaneDelete::Missing => snapshot(&app, json!({})),
        LaneDelete::Last => {
            task_shared::toast(
                &app,
                Some(ToastKind::Warn),
                "至少保留一个分组",
                "可以改名或清空任务，但不能删掉最后一个。",
            );
            snapshot(&app, json!({}))
        }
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
    found.and_then(|found| if found { publish(&app, json!({})) } else { snapshot(&app, json!({})) })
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
    found.and_then(|found| if found { publish(&app, json!({})) } else { snapshot(&app, json!({})) })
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

/// 拖动换位：把分组放到目标行的指定列。
#[tauri::command]
pub fn lane_move(app: AppHandle, id: String, row: f64, index: f64) -> Result<Value, CommandError> {
    let moved = edit_board(&app, |board| {
        let from_row = board
            .lanes
            .iter()
            .find(|lane| lane.id == id)
            .map(|lane| lane.row);
        if !move_lane(board, &id, row, index) {
            return Ok(None);
        }
        let target_row = board
            .lanes
            .iter()
            .find(|lane| lane.id == id)
            .map(|lane| lane.row)
            .unwrap_or(0);
        Ok(Some((from_row, target_row)))
    })?;
    let Some((from_row, target_row)) = moved else {
        return snapshot(&app, json!({}));
    };
    let title = if from_row == Some(target_row) {
        "分组已排序".to_string()
    } else {
        format!("分组已移动到第 {} 行", target_row + 1)
    };
    task_shared::toast(&app, None, title, "看板会按新的行与顺序排列。");
    publish(&app, json!({}))
}

/// 分组顶部快速输入：非空标题插到本组最前。
#[tauri::command]
pub fn lane_task_add(app: AppHandle, lane_id: String, title: String) -> Result<Value, CommandError> {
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
    let Some(lane_name) = inserted else {
        return snapshot(&app, json!({}));
    };
    task_shared::toast(&app, None, "任务已添加", format!("{lane_name} · {title}"));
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
            rewrite_tasks(lane, |forest| Ok(task_tree::set_level(forest, &task_id, delta)?.depth()))?
        };
        Ok(Some(level))
    })?;
    let Some(level) = level else {
        return snapshot(&app, json!({}));
    };
    task_shared::toast(&app, None, "层级已调整", format!("第 {level} 级"));
    publish(&app, json!({}))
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

/// 修改草稿行的名称，超出 24 字截断。
#[tauri::command]
pub fn group_name(app: AppHandle, index: f64, name: String) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    {
        let mut state = ui();
        if let Some(row) = state.group_draft.get_mut(index) {
            row.name = name.chars().take(task_tree::MAX_LANE_NAME_CHARS).collect();
        }
    }
    snapshot(&app, draft_extras())
}

/// 删除草稿行；对应分组随之删除。
#[tauri::command]
pub fn group_del(app: AppHandle, index: f64) -> Result<Value, CommandError> {
    let index = index.round().max(0.0) as usize;
    let len = ui().group_draft.len();
    if index >= len {
        return snapshot(&app, draft_extras());
    }
    if len <= 1 {
        task_shared::toast(
            &app,
            Some(ToastKind::Warn),
            "至少保留一个分组",
            "不能删掉最后一个分组。",
        );
        return snapshot(&app, draft_extras());
    }
    let row = ui().group_draft.remove(index);
    edit_board(&app, |board| {
        board.lanes.retain(|lane| lane.id != row.id);
        Ok(())
    })?;
    task_shared::toast(&app, None, "已删除分组", row.name);
    publish(&app, draft_extras())
}

/// 保存分组管理：应用名称、配色与顺序。
#[tauri::command]
pub fn group_save(app: AppHandle) -> Result<Value, CommandError> {
    let draft = ui().group_draft.clone();
    if draft.is_empty() {
        return snapshot(&app, json!({}));
    }
    let total = edit_board(&app, |board| {
        apply_group_draft(board, &draft);
        Ok(board.lanes.len())
    })?;
    task_shared::toast(&app, None, "分组已保存", format!("{total} 个分组"));
    publish(&app, draft_extras())
}

/// 打开导入弹窗：默认覆盖当前看板。
#[tauri::command]
pub fn board_import(app: AppHandle) -> Result<Value, CommandError> {
    snapshot(&app, json!({ "mdImport": { "text": "", "mode": "replace" } }))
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
pub fn md_import_run(app: AppHandle, text: String, mode: Option<String>) -> Result<Value, CommandError> {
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

/// 导出整块看板为 Markdown；`copy` 为真时只提示已复制。
#[tauri::command]
pub fn board_export(app: AppHandle, copy: Option<bool>) -> Result<Value, CommandError> {
    if copy == Some(true) {
        task_shared::toast(&app, None, "已复制到剪贴板", "Markdown 已写入剪贴板。");
        return snapshot(&app, json!({}));
    }
    let board = load_board(&app)?;
    let lanes: Vec<task_tree::Lane> = board.lanes.iter().map(LaneData::to_domain).collect();
    let text = markdown::to_board_markdown(&lanes);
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
