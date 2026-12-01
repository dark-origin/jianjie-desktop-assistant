//! 今日任务命令：清单增删、勾选连带、层级调整与 Markdown 互转。
//!
//! 命令只做「读共享域 → 交给纯操作函数 → 落回共享域 → 广播视图」四步；
//! 勾选连带、完成排序、删除级联等规则全部由 [`crate::domain::task_tree`] 保证。

use std::sync::Mutex;

use serde_json::json;
use tauri::AppHandle;

use crate::app::commands::task_shared::{self, Domain, TaskItem, TodayView};
use crate::app::{engine, events};
use crate::domain::model::{CommandError, Id};
use crate::domain::task_tree;

/// 今日清单的 Markdown 视图开关；属于界面状态，只在本进程内保存。
static MARKDOWN_MODE: Mutex<bool> = Mutex::new(false);

/// 读取 Markdown 视图开关。
pub fn markdown_mode() -> bool {
    *MARKDOWN_MODE.lock().unwrap_or_else(|poison| {
        eprintln!("[today] Markdown 视图锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 写入 Markdown 视图开关。
fn set_markdown_mode(on: bool) {
    *MARKDOWN_MODE.lock().unwrap_or_else(|poison| {
        eprintln!("[today] Markdown 视图锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    }) = on;
}

/// 读取今日清单；数据未初始化时返回空清单。
fn load_items(app: &AppHandle) -> Result<Vec<TaskItem>, CommandError> {
    let Some(value) = task_shared::domain_value(app, Domain::Today) else {
        return Ok(Vec::new());
    };
    let items = value.get("items").cloned().unwrap_or_else(|| json!([]));
    Ok(task_shared::parse_items(&items)?)
}

/// 在状态锁内读取今日清单、执行改动并写回，再去落盘与广播。
///
/// 读取与提交在同一把锁里，两个窗口不会各自读到旧清单、后提交的覆盖前一个；
/// 闭包内不能弹提示条（提示条要再拿一次状态锁），结果交给外层处理。
fn edit_today<T>(
    app: &AppHandle,
    apply: impl FnOnce(&mut Vec<TaskItem>) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    task_shared::update_domain(app, Domain::Today, |value| {
        let payload = value.get("items").cloned().unwrap_or_else(|| json!([]));
        let mut items = task_shared::parse_items(&payload)?;
        let out = apply(&mut items)?;
        *value = json!({ "items": items });
        Ok(out)
    })
}

/// 广播今日视图并返回。
fn publish(app: &AppHandle) -> Result<TodayView, CommandError> {
    let items = load_items(app)?;
    let view = task_shared::today_view(&items, markdown_mode());
    engine::broadcast(app, events::TODAY_CHANGED, &view);
    Ok(view)
}

/// 把扁平任务交给嵌套规则，得到新清单后写回。
fn rewrite(
    items: &mut Vec<TaskItem>,
    apply: impl FnOnce(&mut Vec<task_tree::TaskNode>) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let extras = task_shared::extras_of(items);
    let mut forest = task_shared::forest_of(items);
    apply(&mut forest)?;
    *items = task_shared::flatten_with_extras(&forest, &extras);
    Ok(())
}

/// 在清单末尾追加一条一级任务。
///
/// # Errors
/// 标题为空或超过 80 字归一化失败时返回 [`CommandError`]。
pub fn op_add(items: &mut Vec<TaskItem>, title: &str) -> Result<(), CommandError> {
    let title = task_tree::normalize_quick_title(title)?;
    let id = task_shared::new_id("i");
    rewrite(items, |forest| {
        task_tree::add_task(forest, id, &title)?;
        Ok(())
    })
}

/// 勾选或取消一条任务；整棵子树同步并重排同级顺序。
///
/// # Errors
/// 任务不存在时返回 [`CommandError`]。
pub fn op_toggle(items: &mut Vec<TaskItem>, id: &Id) -> Result<(), CommandError> {
    rewrite(items, |forest| {
        if task_tree::toggle_task(forest, id) {
            Ok(())
        } else {
            Err(CommandError::from(task_tree::task_not_found()))
        }
    })
}

/// 按增量调整层级，整棵子树跟随。
///
/// # Errors
/// 任务不存在、已到下限或前面没有同级任务时返回 [`CommandError`]。
pub fn op_set_level(items: &mut Vec<TaskItem>, id: &Id, delta: i8) -> Result<u8, CommandError> {
    let mut level = 0;
    rewrite(items, |forest| {
        level = task_tree::set_level(forest, id, delta)?.depth();
        Ok(())
    })?;
    Ok(level)
}

/// 删除一条任务及其整棵子树。
///
/// # Returns
/// 被删除任务的后代条数。
///
/// # Errors
/// 任务不存在时返回 [`CommandError`]。
pub fn op_remove(items: &mut Vec<TaskItem>, id: &Id) -> Result<usize, CommandError> {
    let descendants = task_shared::descendant_count(items, id);
    rewrite(items, |forest| {
        if task_tree::remove_task(forest, id) {
            Ok(())
        } else {
            Err(CommandError::from(task_tree::task_not_found()))
        }
    })?;
    Ok(descendants)
}

/// 改任务标题；详情与 Markdown 不限长度。
///
/// # Errors
/// 任务不存在或标题为空时返回 [`CommandError`]。
pub fn op_rename(items: &mut Vec<TaskItem>, id: &Id, title: &str) -> Result<(), CommandError> {
    rewrite(items, |forest| {
        task_tree::rename_task(forest, id, title)?;
        Ok(())
    })
}

/// 在任务下追加一条「新子任务」。
///
/// # Errors
/// 父任务已是三级或不存在时返回 [`CommandError`]。
pub fn op_add_child(items: &mut Vec<TaskItem>, id: &Id) -> Result<(), CommandError> {
    let child = task_shared::new_id("i");
    rewrite(items, |forest| {
        task_tree::add_child(forest, id, child, "新子任务")?;
        Ok(())
    })
}

/// 移除全部已完成任务。
///
/// # Returns
/// 被移除的条数。
pub fn op_clear_completed(items: &mut Vec<TaskItem>) -> usize {
    let before = items.len();
    let extras = task_shared::extras_of(items);
    items.retain(|item| !item.done);
    let mut forest = task_shared::forest_of(items);
    task_tree::sync_levels(&mut forest);
    *items = task_shared::flatten_with_extras(&forest, &extras);
    before - items.len()
}

/// 用 Markdown 文本整体替换清单，按同下标复用旧 id 与附加字段。
pub fn op_load_markdown(items: &mut Vec<TaskItem>, text: &str) {
    let previous = items.clone();
    *items = task_shared::parse_markdown_items(text, &previous);
}

/// 读取今日任务视图。
#[tauri::command]
pub fn today_get(app: AppHandle) -> Result<TodayView, CommandError> {
    let items = load_items(&app)?;
    Ok(task_shared::today_view(&items, markdown_mode()))
}

/// 在清单末尾添加一条一级任务。
#[tauri::command]
pub fn today_add(app: AppHandle, title: String) -> Result<TodayView, CommandError> {
    edit_today(&app, |items| op_add(items, &title))?;
    publish(&app)
}

/// 带 `text` 时按方言整体替换清单；不带时切换 Markdown 视图。
#[tauri::command]
pub fn today_md(app: AppHandle, text: Option<String>) -> Result<TodayView, CommandError> {
    match text {
        Some(text) => {
            edit_today(&app, |items| {
                op_load_markdown(items, &text);
                Ok(())
            })?;
        }
        None => set_markdown_mode(!markdown_mode()),
    }
    publish(&app)
}

/// 移除全部已完成任务，不弹确认。
#[tauri::command]
pub fn today_clear(app: AppHandle) -> Result<TodayView, CommandError> {
    edit_today(&app, |items| Ok(op_clear_completed(items)))?;
    publish(&app)
}

/// 勾选或取消一条任务，整棵子树同步并重排。
#[tauri::command]
pub fn today_toggle(app: AppHandle, id: String) -> Result<TodayView, CommandError> {
    edit_today(&app, |items| op_toggle(items, &id))?;
    publish(&app)
}

/// 打开详情前的存在性校验；不改数据。
#[tauri::command]
pub fn today_edit(app: AppHandle, id: String) -> Result<TodayView, CommandError> {
    let items = load_items(&app)?;
    if task_shared::index_of(&items, &id).is_none() {
        return Err(CommandError::from(task_tree::task_not_found()));
    }
    Ok(task_shared::today_view(&items, markdown_mode()))
}

/// 删除一条任务及其整棵子树。
#[tauri::command]
pub fn today_delete(app: AppHandle, id: String) -> Result<TodayView, CommandError> {
    delete(&app, &id)
}

/// 把一条任务升降一级，整棵子树跟随。
#[tauri::command]
pub fn today_level(app: AppHandle, id: String, delta: i32) -> Result<TodayView, CommandError> {
    let delta = i8::try_from(delta).unwrap_or(0);
    let (before, after) = edit_today(&app, |items| {
        let before = task_shared::level_of(items, &id)
            .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
        let after = op_set_level(items, &id, delta)?;
        Ok((before, after))
    })?;
    if after != before {
        task_shared::toast(&app, None, "层级已调整", format!("第 {after} 级"));
    }
    publish(&app)
}

/// 拖拽重排：把一条任务放到锚点行前/后或成为锚点的子任务。
#[tauri::command]
pub fn today_reorder(
    app: AppHandle,
    task_id: String,
    anchor_id: String,
    before: bool,
    level: i32,
) -> Result<TodayView, CommandError> {
    let level = u8::try_from(level)
        .unwrap_or(1)
        .clamp(1, task_tree::MAX_TASK_DEPTH);
    let outcome = edit_today(&app, |items| {
        task_shared::reorder_to_anchor(items, &task_id, &anchor_id, before, level)
    })?;
    match outcome {
        task_shared::ReorderOutcome::Moved { title, level } => {
            task_shared::toast(&app, None, "任务已移动", format!("{title} · 第 {level} 级"));
        }
        task_shared::ReorderOutcome::Missing | task_shared::ReorderOutcome::Unchanged => {}
    }
    publish(&app)
}

/// 保存详情弹窗里的标题；空标题不保存。
#[tauri::command]
pub fn today_task_save(
    app: AppHandle,
    id: String,
    title: String,
) -> Result<TodayView, CommandError> {
    let first_line = title.trim().lines().next().unwrap_or("").to_string();
    edit_today(&app, |items| op_rename(items, &id, &title))?;
    task_shared::toast(&app, None, "任务已更新", first_line);
    publish(&app)
}

/// 在指定任务后插入一条「新子任务」。
#[tauri::command]
pub fn today_child(app: AppHandle, id: String) -> Result<TodayView, CommandError> {
    edit_today(&app, |items| op_add_child(items, &id))?;
    publish(&app)
}

/// 详情弹窗里的删除，与卡片删除同一套规则与文案。
#[tauri::command]
pub fn today_task_delete(app: AppHandle, id: String) -> Result<TodayView, CommandError> {
    delete(&app, &id)
}

/// 删除一条任务并提示带走了几条子任务。
fn delete(app: &AppHandle, id: &Id) -> Result<TodayView, CommandError> {
    let removed = edit_today(app, |items| {
        let title = task_shared::index_of(items, id)
            .map(|index| items[index].title.clone())
            .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
        let descendants = op_remove(items, id)?;
        Ok((title, descendants))
    })?;
    let (title, descendants) = removed;
    let body = if descendants > 0 {
        format!("{title} 及 {descendants} 个子任务")
    } else {
        title
    };
    task_shared::toast(app, None, "已删除", body);
    publish(app)
}
