//! 今日任务模板命令：模板增删改名、条目编辑与「追加到今日」。
//!
//! 条目编辑复用 [`crate::domain::task_tree`] 的层级与勾选规则；
//! 模板与今日清单都是扁平任务列表，转换交给 [`super::task_shared`]。

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde_json::json;
use tauri::AppHandle;

use crate::app::commands::task_shared::{
    self, Domain, TaskItem, TemplateAppendView, TemplateData, TemplatesView,
};
use crate::app::commands::today_cmd;
use crate::app::{engine, events};
use crate::domain::model::{CommandError, Id};
use crate::domain::task_tree;

/// 模板页的界面状态：选中项、Markdown 写法与追加弹窗的勾选。
#[derive(Debug)]
struct TplUi {
    /// 当前选中的模板 id。
    selected: Option<Id>,
    /// 是否处于 Markdown 写法。
    markdown_mode: bool,
    /// 追加弹窗当前使用的模板 id。
    append_template: Option<Id>,
    /// 追加弹窗勾选的条目 id。
    append_checked: BTreeSet<Id>,
}

impl TplUi {
    /// 空状态：没有选中项、卡片写法、没有勾选。
    const fn new() -> Self {
        Self {
            selected: None,
            markdown_mode: false,
            append_template: None,
            append_checked: BTreeSet::new(),
        }
    }
}

/// 进程内模板页界面状态。
static UI: Mutex<TplUi> = Mutex::new(TplUi::new());

/// 读取界面状态。
fn ui() -> std::sync::MutexGuard<'static, TplUi> {
    UI.lock().unwrap_or_else(|poison| {
        eprintln!("[templates] TplUi 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 读取模板列表；数据未初始化时为空。
fn load_templates(app: &AppHandle) -> Result<Vec<TemplateData>, CommandError> {
    let Some(value) = task_shared::domain_value(app, Domain::Templates) else {
        return Ok(Vec::new());
    };
    Ok(task_shared::parse_templates(&value)?)
}

/// 把模板列表写回共享域并提交。
fn save_templates(app: &AppHandle, templates: &[TemplateData]) -> Result<(), CommandError> {
    let payload = serde_json::to_value(templates).map_err(|err| {
        eprintln!(
            "[templates] 序列化模板列表失败 count={}：{err}",
            templates.len()
        );
        CommandError::from(task_shared::invalid_payload(&err.to_string()))
    })?;
    task_shared::update_domain(app, Domain::Templates, |value| {
        *value = payload;
        Ok(())
    })
}

/// 读取今日清单。
fn load_today(app: &AppHandle) -> Result<Vec<TaskItem>, CommandError> {
    let Some(value) = task_shared::domain_value(app, Domain::Today) else {
        return Ok(Vec::new());
    };
    let items = value.get("items").cloned().unwrap_or_else(|| json!([]));
    Ok(task_shared::parse_items(&items)?)
}

/// 把今日清单写回共享域并提交。
fn save_today(app: &AppHandle, items: &[TaskItem]) -> Result<(), CommandError> {
    let payload = serde_json::to_value(items).map_err(|err| {
        eprintln!(
            "[templates] 序列化今日任务失败 count={}：{err}",
            items.len()
        );
        CommandError::from(task_shared::invalid_payload(&err.to_string()))
    })?;
    task_shared::update_domain(app, Domain::Today, |value| {
        *value = json!({ "items": payload });
        Ok(())
    })
}

/// 拼装模板管理页视图。
fn build_view(templates: &[TemplateData]) -> TemplatesView {
    let state = ui();
    task_shared::templates_view(templates, state.selected.as_ref(), state.markdown_mode)
}

/// 广播模板视图并返回。
fn publish(app: &AppHandle) -> Result<TemplatesView, CommandError> {
    let templates = load_templates(app)?;
    let view = build_view(&templates);
    engine::broadcast(app, events::TEMPLATES_CHANGED, &view);
    Ok(view)
}

/// 状态回落后拼装视图而不广播。
fn snapshot(app: &AppHandle) -> Result<TemplatesView, CommandError> {
    let templates = load_templates(app)?;
    Ok(build_view(&templates))
}

/// 当前选中的模板下标：选中项失效时回落到第一个。
fn current_index(templates: &[TemplateData]) -> Option<usize> {
    let state = ui();
    state
        .selected
        .as_ref()
        .and_then(|id| templates.iter().position(|template| &template.id == id))
        .or(if templates.is_empty() { None } else { Some(0) })
}

/// 对当前模板的条目执行一次规则改写。
fn rewrite_current(
    templates: &mut [TemplateData],
    apply: impl FnOnce(&mut Vec<TaskItem>) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let index = current_index(templates)
        .ok_or_else(|| CommandError::from(task_shared::invalid_payload("还没有模板")))?;
    apply(&mut templates[index].items)
}

/// 对条目执行一次嵌套规则改写。
fn rewrite_items(
    items: &mut Vec<TaskItem>,
    apply: impl FnOnce(&mut Vec<task_tree::TaskNode>) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    let extras = task_shared::extras_of(items);
    let mut forest = task_shared::forest_of(items);
    apply(&mut forest)?;
    *items = task_shared::flatten_with_extras(&forest, &extras);
    Ok(())
}

/// 新建「新模板」，内含一条「第一件事」。
pub fn op_add(templates: &mut Vec<TemplateData>) -> Id {
    let id = task_shared::new_id("tp");
    templates.push(TemplateData {
        id: id.clone(),
        name: "新模板".into(),
        items: vec![TaskItem::new(
            task_shared::new_id("i"),
            "第一件事",
            1,
            false,
        )],
    });
    id
}

/// 用今日清单生成模板，只复制标题与层级。
///
/// # Returns
/// 新模板 id；今日没有任务时返回 `None`。
pub fn op_capture(templates: &mut Vec<TemplateData>, today: &[TaskItem]) -> Option<Id> {
    if today.is_empty() {
        return None;
    }
    let id = task_shared::new_id("tp");
    let items = today
        .iter()
        .map(|item| {
            TaskItem::new(
                task_shared::new_id("i"),
                item.title.clone(),
                item.depth(),
                false,
            )
        })
        .collect();
    templates.push(TemplateData {
        id: id.clone(),
        name: format!("今日清单 {} 条", today.len()),
        items,
    });
    Some(id)
}

/// 把模板条目改写成 Markdown 文本对应的结构。
pub fn op_load_markdown(template: &mut TemplateData, text: &str) {
    let previous = template.items.clone();
    template.items = task_shared::parse_markdown_items(text, &previous);
}

/// 在模板末尾追加一条一级条目；输入为空时叫「新任务」。
///
/// # Errors
/// 标题超过 80 字归一化失败时返回 [`CommandError`]。
pub fn op_item_add(template: &mut TemplateData, title: &str) -> Result<(), CommandError> {
    let typed = title.trim();
    let title = if typed.is_empty() {
        "新任务".to_string()
    } else {
        task_tree::normalize_quick_title(typed)?
    };
    let id = task_shared::new_id("i");
    let mut items = std::mem::take(&mut template.items);
    rewrite_items(&mut items, |forest| {
        task_tree::add_task(forest, id, &title)?;
        Ok(())
    })?;
    template.items = items;
    Ok(())
}

/// 删除一条条目及其子树。
///
/// # Returns
/// 被删除条目的标题。
///
/// # Errors
/// 条目不存在时返回 [`CommandError`]。
pub fn op_item_delete(template: &mut TemplateData, id: &Id) -> Result<String, CommandError> {
    let title = task_shared::index_of(&template.items, id)
        .map(|index| template.items[index].title.clone())
        .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    let mut items = std::mem::take(&mut template.items);
    rewrite_items(&mut items, |forest| {
        if task_tree::remove_task(forest, id) {
            Ok(())
        } else {
            Err(CommandError::from(task_tree::task_not_found()))
        }
    })?;
    template.items = items;
    Ok(title)
}

/// 勾选或取消条目，整棵子树同步并重排同级顺序。
///
/// # Errors
/// 条目不存在时返回 [`CommandError`]。
pub fn op_item_toggle(template: &mut TemplateData, id: &Id) -> Result<(), CommandError> {
    let mut items = std::mem::take(&mut template.items);
    let result = rewrite_items(&mut items, |forest| {
        if task_tree::toggle_task(forest, id) {
            Ok(())
        } else {
            Err(CommandError::from(task_tree::task_not_found()))
        }
    });
    template.items = items;
    result
}

/// 在条目后插入一条「新子任务」，父条目已是三级时报错。
///
/// # Errors
/// 条目不存在或已到三级时返回 [`CommandError`]。
pub fn op_item_child(template: &mut TemplateData, id: &Id) -> Result<(), CommandError> {
    let mut items = std::mem::take(&mut template.items);
    let result = rewrite_items(&mut items, |forest| {
        task_tree::add_child(forest, id, task_shared::new_id("i"), "新子任务")?;
        Ok(())
    });
    template.items = items;
    result
}

/// 在界面状态里挑模板下标：优先追加目标，其次当前选中，最后第一条。
fn pick_index(state: &TplUi, templates: &[TemplateData]) -> Option<usize> {
    state
        .append_template
        .as_ref()
        .and_then(|id| templates.iter().position(|template| &template.id == id))
        .or_else(|| {
            state
                .selected
                .as_ref()
                .and_then(|id| templates.iter().position(|template| &template.id == id))
                .or(if templates.is_empty() { None } else { Some(0) })
        })
}

/// 追加弹窗使用的模板下标：优先追加目标，失效时回落到当前模板。
fn append_index(templates: &[TemplateData]) -> Option<usize> {
    pick_index(&ui(), templates)
}

/// 追加目标模板的只读引用。
fn append_template(templates: &[TemplateData]) -> Option<&TemplateData> {
    append_index(templates).map(|index| &templates[index])
}

/// 拼装追加弹窗视图。
fn append_snapshot(app: &AppHandle) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(app)?;
    let today = load_today(app)?;
    let state = ui();
    let index = pick_index(&state, &templates);
    let template = index.map(|index| &templates[index]);
    Ok(task_shared::append_view(
        template,
        &today,
        &state.append_checked,
    ))
}

/// 把勾选条目接到今日清单末尾，跳过重名。
///
/// # Returns
/// 新增条数与跳过条数。
pub fn append_to_today(
    checked: &BTreeSet<Id>,
    template: &TemplateData,
    today: &mut Vec<TaskItem>,
) -> (usize, usize) {
    let mut stack: Vec<(u8, u8)> = Vec::new();
    let mut picks: Vec<(String, u8)> = Vec::new();
    for item in &template.items {
        if !checked.contains(&item.id) {
            continue;
        }
        let level = item.depth();
        while stack.last().is_some_and(|(raw, _)| *raw >= level) {
            stack.pop();
        }
        let effective = stack
            .last()
            .map(|(_, eff)| (eff + 1).min(task_tree::MAX_TASK_DEPTH))
            .unwrap_or(1);
        stack.push((level, effective));
        picks.push((item.title.clone(), effective));
    }

    let mut titles: BTreeSet<String> = today.iter().map(|item| item.title.clone()).collect();
    let mut added = 0;
    let mut skipped = 0;
    for (title, level) in picks {
        let title = title.trim().to_string();
        if title.is_empty() || titles.contains(&title) {
            skipped += 1;
            continue;
        }
        titles.insert(title.clone());
        today.push(TaskItem::new(task_shared::new_id("i"), title, level, false));
        added += 1;
    }
    (added, skipped)
}

/// 拉取模板视图。
#[tauri::command]
pub fn templates_get(app: AppHandle) -> Result<TemplatesView, CommandError> {
    snapshot(&app)
}

/// 选中一个模板。
#[tauri::command]
pub fn tpl_select(app: AppHandle, id: String) -> Result<TemplatesView, CommandError> {
    let templates = load_templates(&app)?;
    if templates.iter().any(|template| template.id == id) {
        ui().selected = Some(id);
    }
    Ok(build_view(&templates))
}

/// 新建「新模板」并立即选中。
#[tauri::command]
pub fn tpl_add(app: AppHandle) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let id = op_add(&mut templates);
    ui().selected = Some(id);
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 用今日清单生成模板。
#[tauri::command]
pub fn tpl_capture(app: AppHandle) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let today = load_today(&app)?;
    let Some(id) = op_capture(&mut templates, &today) else {
        task_shared::toast(
            &app,
            Some(crate::domain::model::ToastKind::Warn),
            "今天还没有任务",
            "先在今日任务窗口写几条，再生成模板。",
        );
        return snapshot(&app);
    };
    let count = templates
        .iter()
        .find(|template| template.id == id)
        .map(|template| template.items.len())
        .unwrap_or(0);
    ui().selected = Some(id);
    save_templates(&app, &templates)?;
    task_shared::toast(
        &app,
        None,
        "已生成模板",
        format!("共 {count} 条任务，可在今日任务里一键套用。"),
    );
    publish(&app)
}

/// 删除一个模板，删后选中剩余第一条。
#[tauri::command]
pub fn tpl_del(app: AppHandle, id: String) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    if !templates.iter().any(|template| template.id == id) {
        return snapshot(&app);
    }
    templates.retain(|template| template.id != id);
    ui().selected = None;
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 改模板名；清空后变成「未命名模板」。
#[tauri::command]
pub fn tpl_name(app: AppHandle, id: String, name: String) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let Some(template) = templates.iter_mut().find(|template| template.id == id) else {
        return snapshot(&app);
    };
    let trimmed = name.trim();
    template.name = if trimmed.is_empty() {
        "未命名模板".to_string()
    } else {
        trimmed.to_string()
    };
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 切换卡片与 Markdown 写法；带 `text` 时按方言整体回写条目。
#[tauri::command]
pub fn tpl_md(app: AppHandle, text: Option<String>) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    match text {
        Some(text) => {
            let index = current_index(&templates)
                .ok_or_else(|| CommandError::from(task_shared::invalid_payload("还没有模板")))?;
            op_load_markdown(&mut templates[index], &text);
            save_templates(&app, &templates)?;
        }
        None => {
            let next = !ui().markdown_mode;
            ui().markdown_mode = next;
        }
    }
    publish(&app)
}

/// 在末尾新增一条一级条目。
#[tauri::command]
pub fn tpl_item_new(app: AppHandle, title: String) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let index = match current_index(&templates) {
        Some(index) => index,
        None => return snapshot(&app),
    };
    op_item_add(&mut templates[index], &title)?;
    ui().markdown_mode = false;
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 保存条目标题；空标题提示后不写入。
#[tauri::command]
pub fn tpl_item_save(
    app: AppHandle,
    id: String,
    title: String,
) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let result = rewrite_current(&mut templates, |items| {
        rewrite_items(items, |forest| {
            task_tree::rename_task(forest, &id, &title)?;
            Ok(())
        })
    });
    if let Err(err) = result {
        if err.code == task_tree::ERR_TASK_TITLE_EMPTY {
            task_shared::toast(
                &app,
                Some(crate::domain::model::ToastKind::Warn),
                "标题不能为空",
                "",
            );
        }
        return Err(err);
    }
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 删除条目及其子树；详情弹窗里删除时静默。
#[tauri::command]
pub fn tpl_item_delete(
    app: AppHandle,
    id: String,
    silent: Option<bool>,
) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let index =
        current_index(&templates).ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    let title = op_item_delete(&mut templates[index], &id)?;
    save_templates(&app, &templates)?;
    if silent != Some(true) {
        task_shared::toast(&app, None, "模板待办已删除", title);
    }
    publish(&app)
}

/// 勾选或取消条目，整棵子树同步并重排。
#[tauri::command]
pub fn tpl_item_toggle(app: AppHandle, id: String) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let index =
        current_index(&templates).ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    op_item_toggle(&mut templates[index], &id)?;
    ui().markdown_mode = false;
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 调整条目层级，整棵子树跟随。
#[tauri::command]
pub fn tpl_item_level(
    app: AppHandle,
    id: String,
    delta: i32,
) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let before = current_index(&templates)
        .and_then(|index| task_shared::level_of(&templates[index].items, &id))
        .ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    let delta = i8::try_from(delta).unwrap_or(0);
    let mut after = before;
    rewrite_current(&mut templates, |items| {
        rewrite_items(items, |forest| {
            after = task_tree::set_level(forest, &id, delta)?.depth();
            Ok(())
        })
    })?;
    save_templates(&app, &templates)?;
    if after != before {
        task_shared::toast(&app, None, "层级已调整", format!("第 {after} 级"));
    }
    publish(&app)
}

/// 拖拽重排当前模板的一条条目：放到锚点行前/后或成为锚点的子任务。
#[tauri::command]
pub fn tpl_item_reorder(
    app: AppHandle,
    task_id: String,
    anchor_id: String,
    before: bool,
    level: i32,
) -> Result<TemplatesView, CommandError> {
    let level = u8::try_from(level)
        .unwrap_or(1)
        .clamp(1, task_tree::MAX_TASK_DEPTH);
    let mut templates = load_templates(&app)?;
    rewrite_current(&mut templates, |items| {
        task_shared::reorder_to_anchor(items, &task_id, &anchor_id, before, level)?;
        Ok(())
    })?;
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 在条目后插入一条「新子任务」，最多三级。
#[tauri::command]
pub fn tpl_item_child(app: AppHandle, id: String) -> Result<TemplatesView, CommandError> {
    let mut templates = load_templates(&app)?;
    let index =
        current_index(&templates).ok_or_else(|| CommandError::from(task_tree::task_not_found()))?;
    op_item_child(&mut templates[index], &id)?;
    ui().markdown_mode = false;
    save_templates(&app, &templates)?;
    publish(&app)
}

/// 打开追加弹窗：没有模板时只给提示。
#[tauri::command]
pub fn tpl_append_open(app: AppHandle) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(&app)?;
    let Some(index) = current_index(&templates) else {
        task_shared::toast(
            &app,
            Some(crate::domain::model::ToastKind::Warn),
            "还没有模板",
            "去设置里的「今日任务模板」先新增一个。",
        );
        return Err(CommandError::from(task_shared::invalid_payload(
            "还没有模板，去设置里的「今日任务模板」先新增一个。",
        )));
    };
    let today = load_today(&app)?;
    let template = &templates[index];
    let checked = task_shared::default_checked(template, &today);
    {
        let mut state = ui();
        state.append_template = Some(template.id.clone());
        state.append_checked = checked;
    }
    append_snapshot(&app)
}

/// 在追加弹窗里换一个模板，勾选按今日已有情况重算。
#[tauri::command]
pub fn tpl_append_tpl(app: AppHandle, id: String) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(&app)?;
    if let Some(template) = templates.iter().find(|template| template.id == id) {
        let today = load_today(&app)?;
        let checked = task_shared::default_checked(template, &today);
        let mut state = ui();
        state.append_template = Some(template.id.clone());
        state.append_checked = checked;
    }
    append_snapshot(&app)
}

/// 勾选或取消一条可追加条目；今日已有的条目忽略。
#[tauri::command]
pub fn tpl_append_toggle(app: AppHandle, id: String) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(&app)?;
    let today = load_today(&app)?;
    if let Some(template) = append_template(&templates)
        && let Some(item) = template.items.iter().find(|item| item.id == id)
        && !today.iter().any(|entry| entry.title == item.title)
    {
        let mut state = ui();
        if !state.append_checked.remove(&item.id) {
            state.append_checked.insert(item.id.clone());
        }
    }
    append_snapshot(&app)
}

/// 全选：只勾今天没有的条目。
#[tauri::command]
pub fn tpl_append_all(app: AppHandle) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(&app)?;
    let today = load_today(&app)?;
    let checked = append_template(&templates)
        .map(|template| task_shared::default_checked(template, &today))
        .unwrap_or_default();
    ui().append_checked = checked;
    append_snapshot(&app)
}

/// 全不选。
#[tauri::command]
pub fn tpl_append_none(app: AppHandle) -> Result<TemplateAppendView, CommandError> {
    ui().append_checked.clear();
    append_snapshot(&app)
}

/// 追加勾选条目到今日清单，跳过重名，并广播今日与模板视图。
#[tauri::command]
pub fn tpl_append_ok(app: AppHandle) -> Result<TemplateAppendView, CommandError> {
    let templates = load_templates(&app)?;
    let Some(template) = append_template(&templates) else {
        return append_snapshot(&app);
    };
    let checked = ui().append_checked.clone();
    if checked.is_empty() {
        return append_snapshot(&app);
    }
    let template = template.clone();
    let mut today = load_today(&app)?;
    let (added, skipped) = append_to_today(&checked, &template, &mut today);
    if added > 0 {
        save_today(&app, &today)?;
        let suffix = if skipped > 0 {
            format!("，跳过 {skipped} 条")
        } else {
            String::new()
        };
        task_shared::toast(
            &app,
            None,
            format!("已追加 {added} 条"),
            format!("来自「{}」{suffix}", template.name),
        );
        let view = task_shared::today_view(&today, today_cmd::markdown_mode());
        engine::broadcast(&app, events::TODAY_CHANGED, &view);
    } else {
        task_shared::toast(
            &app,
            Some(crate::domain::model::ToastKind::Warn),
            "没有可追加的条目",
            "勾选的内容今日已经有了。",
        );
    }
    publish(&app)?;
    append_snapshot(&app)
}
