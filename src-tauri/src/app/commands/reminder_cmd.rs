//! 提醒管理命令：列表增删、编辑区字段、时间点、剩余时间占位符与预览。
//!
//! 提醒列表在设置中心里是「编辑中的草稿」，不直接写共享数据；保存与取消由
//! [`crate::app::commands::settings_cmd`] 负责。周期文案与单位换算取自领域层，
//! 界面只渲染本模块拼好的视图。

use std::sync::Mutex;

use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::app::commands::settings_cmd;
use crate::app::commands::ui::{self, RemindersView, UiState};
use crate::app::state::{self, AppState};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::model::{
    CommandError, DurationUnit, PreviewRequest, Reminder, ReminderKind, ReminderMode, SessionForm,
    SessionKind, ToastKind,
};
use crate::domain::reminder::{self, ReminderField};

/// 提醒草稿的纯规则，命令包装与集成测试共用。
pub mod rules {
    use super::*;

    /// 当前提醒视图。
    pub fn view(state: &AppState, ui: &mut UiState) -> RemindersView {
        ui::reminders_view(state, ui)
    }

    /// 选中一条提醒；找不到时保持原选中项。
    pub fn select(state: &AppState, ui: &mut UiState, id: &str) -> RemindersView {
        ui::ensure(state, ui);
        if ui::reminders_draft(ui).iter().any(|item| item.id == id) {
            ui.selected_reminder = Some(id.to_string());
        }
        ui::reminders_view(state, ui)
    }

    /// 翻转一条提醒的启用开关。
    pub fn toggle(state: &AppState, ui: &mut UiState, id: &str) -> RemindersView {
        ui::ensure(state, ui);
        if let Some(reminder) = find_mut(ui, id) {
            reminder::toggle_enabled(reminder);
        }
        ui::reminders_view(state, ui)
    }

    /// 新增一条提醒并选中它。
    pub fn add(state: &AppState, ui: &mut UiState, kind: ReminderKind) -> RemindersView {
        ui::ensure(state, ui);
        let id = ui.next_id("r");
        let reminder = reminder::create(id.clone(), kind);
        ui::reminders_draft(ui).push(reminder);
        ui.selected_reminder = Some(id);
        ui::reminders_view(state, ui)
    }

    /// 删除一条提醒；只剩一条时由领域层拒绝。
    ///
    /// # Errors
    /// 找不到返回 `reminder-not-found`；只剩一条返回 `reminder-last`。
    pub fn del(state: &AppState, ui: &mut UiState, id: &str) -> Result<RemindersView, DomainError> {
        ui::ensure(state, ui);
        reminder::remove(ui::reminders_draft(ui), id)?;
        let first = ui::reminders_draft(ui).first().map(|item| item.id.clone());
        ui.selected_reminder = first;
        Ok(ui::reminders_view(state, ui))
    }

    /// 切换提醒方式。
    pub fn set_mode(state: &AppState, ui: &mut UiState, id: &str, mode: &str) -> RemindersView {
        ui::ensure(state, ui);
        let mode = match mode {
            "fixed" => ReminderMode::Fixed,
            "interval" => ReminderMode::Interval,
            _ => return ui::reminders_view(state, ui),
        };
        if let Some(reminder) = find_mut(ui, id) {
            reminder::set_mode(reminder, mode);
        }
        ui::reminders_view(state, ui)
    }

    /// 追加一组时间点。
    ///
    /// # Errors
    /// 找不到提醒返回 `reminder-not-found`。
    pub fn time_add(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
    ) -> Result<RemindersView, DomainError> {
        ui::ensure(state, ui);
        let reminder =
            find_mut(ui, id).ok_or_else(|| DomainError::new("reminder-not-found", "提醒不存在"))?;
        reminder::add_time(reminder);
        Ok(ui::reminders_view(state, ui))
    }

    /// 删除一组时间点。
    ///
    /// # Errors
    /// 找不到提醒返回 `reminder-not-found`；下标越界返回 `time-index`。
    pub fn time_del(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
        index: usize,
    ) -> Result<RemindersView, DomainError> {
        ui::ensure(state, ui);
        let reminder =
            find_mut(ui, id).ok_or_else(|| DomainError::new("reminder-not-found", "提醒不存在"))?;
        reminder::remove_time(reminder, index)?;
        Ok(ui::reminders_view(state, ui))
    }

    /// 改写一组时间点。
    ///
    /// # Errors
    /// 找不到提醒返回 `reminder-not-found`；下标越界或格式错误时返回对应错误。
    pub fn time_set(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
        index: usize,
        value: &str,
    ) -> Result<RemindersView, DomainError> {
        ui::ensure(state, ui);
        let reminder =
            find_mut(ui, id).ok_or_else(|| DomainError::new("reminder-not-found", "提醒不存在"))?;
        reminder::set_time(reminder, index, value)?;
        Ok(ui::reminders_view(state, ui))
    }

    /// 写入编辑区的一个字段。
    ///
    /// # Errors
    /// 时段格式、弹窗时长或类型不可改等规则失败时返回对应领域错误。
    pub fn field(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
        field: &str,
        raw: &Value,
    ) -> Result<RemindersView, DomainError> {
        ui::ensure(state, ui);
        let Some(field) = parse_field(field, raw) else {
            return Ok(ui::reminders_view(state, ui));
        };
        let Some(reminder) = find_mut(ui, id) else {
            return Ok(ui::reminders_view(state, ui));
        };
        reminder::set_field(reminder, field)?;
        Ok(ui::reminders_view(state, ui))
    }

    /// 在锁屏设置的预提醒正文里插入剩余时间占位符。
    pub fn insert_var(
        state: &AppState,
        ui: &mut UiState,
        _id: &str,
        caret: usize,
    ) -> RemindersView {
        ui::ensure(state, ui);
        if let Some(draft) = ui.config_draft.as_mut() {
            reminder::insert_remaining(&mut draft.pre_body, caret);
        }
        ui::reminders_view(state, ui)
    }

    /// 组装卡片预览请求：锁屏提醒进预提醒，弹窗提醒进弹窗卡。
    pub fn preview_request(state: &AppState, ui: &mut UiState, id: &str) -> Option<PreviewRequest> {
        ui::ensure(state, ui);
        let reminder = ui::reminders_draft(ui)
            .iter()
            .find(|item| item.id == id)?
            .clone();
        let kind = match reminder.kind {
            ReminderKind::Lock => SessionKind::Prelock,
            ReminderKind::Popup => SessionKind::Popup,
        };
        Some(PreviewRequest {
            kind,
            form: Some(SessionForm::Fullscreen),
            reminder: Some(reminder),
            reminder_id: Some(id.to_string()),
            item_id: None,
        })
    }

    /// 组装正式锁屏预览请求。
    pub fn lock_preview_request(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
    ) -> Option<PreviewRequest> {
        ui::ensure(state, ui);
        let reminder = ui::reminders_draft(ui)
            .iter()
            .find(|item| item.id == id)?
            .clone();
        Some(PreviewRequest {
            kind: SessionKind::Lock,
            form: None,
            reminder: Some(reminder),
            reminder_id: Some(id.to_string()),
            item_id: None,
        })
    }

    /// 按 id 找一条提醒的可变引用。
    fn find_mut<'a>(ui: &'a mut UiState, id: &str) -> Option<&'a mut Reminder> {
        ui::reminders_draft(ui)
            .iter_mut()
            .find(|item| item.id == id)
    }

    /// 把命令入参收窄成一次字段写入。
    fn parse_field(field: &str, raw: &Value) -> Option<ReminderField> {
        match field {
            "name" => Some(ReminderField::Name(text(raw))),
            "title" => Some(ReminderField::Title(text(raw))),
            "body" => Some(ReminderField::Body(text(raw))),
            "gap" => Some(ReminderField::Gap(amount(raw))),
            "lockDuration" => Some(ReminderField::LockDuration(amount(raw))),
            "gapUnit" => parse_unit(raw).map(ReminderField::GapUnit),
            "lockDurationUnit" => parse_unit(raw).map(ReminderField::LockDurationUnit),
            "popupHoldUnit" => parse_unit(raw).map(ReminderField::PopupHoldUnit),
            "from" => Some(ReminderField::From(text(raw))),
            "to" => Some(ReminderField::To(text(raw))),
            "popupHold" => Some(ReminderField::PopupHold(amount(raw))),
            "noiseEnabled" => raw.as_bool().map(ReminderField::NoiseEnabled),
            "noiseId" => Some(ReminderField::NoiseId(text(raw))),
            "contentVideo" => Some(ReminderField::ContentVideo(text(raw))),
            "contentBg" => Some(ReminderField::ContentBg(text(raw))),
            _ => None,
        }
    }

    /// 读取字符串参数；数字按十进制文本处理。
    fn text(raw: &Value) -> String {
        match raw {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        }
    }

    /// 读取非负整数参数。
    fn amount(raw: &Value) -> u32 {
        let value = raw.as_i64().unwrap_or_else(|| {
            raw.as_f64()
                .map(|value| value.round() as i64)
                .unwrap_or_default()
        });
        u32::try_from(value.clamp(0, i64::from(u32::MAX))).unwrap_or_default()
    }

    /// 把单位参数收窄成显示单位。
    fn parse_unit(raw: &Value) -> Option<DurationUnit> {
        match raw.as_str() {
            Some("sec") => Some(DurationUnit::Sec),
            Some("min") => Some(DurationUnit::Min),
            Some("hour") => Some(DurationUnit::Hour),
            _ => None,
        }
    }
}

/// 广播提醒视图，并顺带刷新设置中心的未保存标记。
pub fn publish(app: &AppHandle) {
    let manager = app.state::<Mutex<AppState>>();
    let view = {
        let guard = state::lock(&manager);
        let mut ui = ui::lock_ui();
        ui::reminders_view(&guard, &mut ui)
    };
    engine::broadcast(app, events::REMINDER_CHANGED, &view);
    settings_cmd::publish(app);
}

/// 读取提醒管理视图。
#[tauri::command]
pub fn reminders_get(state: State<'_, Mutex<AppState>>) -> RemindersView {
    let guard = state::lock(&state);
    let mut ui = ui::lock_ui();
    rules::view(&guard, &mut ui)
}

/// 选中一条提醒。
#[tauri::command]
pub fn rem_select(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::select(&guard, &mut ui, &id)
    };
    publish(&app);
    Ok(view)
}

/// 翻转启用开关。
#[tauri::command]
pub fn rem_on(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::toggle(&guard, &mut ui, &id)
    };
    publish(&app);
    Ok(view)
}

/// 新增一条提醒。
#[tauri::command]
pub fn rem_add(
    kind: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let kind = if kind == "lock" {
        ReminderKind::Lock
    } else {
        ReminderKind::Popup
    };
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::add(&guard, &mut ui, kind)
    };
    publish(&app);
    let title = if kind == ReminderKind::Lock {
        "已新增锁屏提醒"
    } else {
        "已新增弹窗提醒"
    };
    ui::toast(&app, ToastKind::Ok, title, "补全内容与时间后保存。");
    Ok(view)
}

/// 删除一条提醒。
#[tauri::command]
pub fn rem_del(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let outcome = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::del(&guard, &mut ui, &id)
    };
    match outcome {
        Ok(view) => {
            publish(&app);
            Ok(view)
        }
        Err(err) => {
            if err.code == "reminder-last" {
                ui::toast(
                    &app,
                    ToastKind::Warn,
                    "至少保留一条提醒",
                    "可以先关闭它，而不是删除。",
                );
            }
            publish(&app);
            Err(err.into())
        }
    }
}

/// 切换提醒方式。
#[tauri::command]
pub fn rem_seg(
    id: String,
    value: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::set_mode(&guard, &mut ui, &id, &value)
    };
    publish(&app);
    Ok(view)
}

/// 追加一组时间点。
#[tauri::command]
pub fn rem_time_add(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = run(&state, |guard, ui| rules::time_add(guard, ui, &id))?;
    publish(&app);
    Ok(view)
}

/// 删除一组时间点。
#[tauri::command]
pub fn rem_time_del(
    id: String,
    index: i64,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = run(&state, |guard, ui| {
        rules::time_del(guard, ui, &id, clamp_index(index))
    })?;
    publish(&app);
    Ok(view)
}

/// 改写一组时间点。
#[tauri::command]
pub fn rem_time(
    id: String,
    index: i64,
    value: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = run(&state, |guard, ui| {
        rules::time_set(guard, ui, &id, clamp_index(index), &value)
    })?;
    publish(&app);
    Ok(view)
}

/// 写入编辑区的一个字段。
#[tauri::command]
pub fn rem_field(
    id: String,
    field: String,
    value: Value,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = run(&state, |guard, ui| {
        rules::field(guard, ui, &id, &field, &value)
    })?;
    publish(&app);
    Ok(view)
}

/// 插入剩余时间占位符。
#[tauri::command]
pub fn rem_var(
    id: String,
    caret: i64,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::insert_var(&guard, &mut ui, &id, clamp_index(caret))
    };
    publish(&app);
    Ok(view)
}

/// 预览当前提醒对应的页面。
#[tauri::command]
pub fn rem_preview(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let (view, request) = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        let request = rules::preview_request(&guard, &mut ui, &id);
        (ui::reminders_view(&guard, &mut ui), request)
    };
    preview(&app, request);
    Ok(view)
}

/// 预览正式锁屏。
#[tauri::command]
pub fn rem_lock_preview(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<RemindersView, CommandError> {
    let (view, request) = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        let request = rules::lock_preview_request(&guard, &mut ui, &id);
        (ui::reminders_view(&guard, &mut ui), request)
    };
    preview(&app, request);
    Ok(view)
}

/// 执行一条提醒规则：拿锁、改状态、返回视图。
fn run<T, F>(state: &State<'_, Mutex<AppState>>, apply: F) -> Result<T, CommandError>
where
    F: FnOnce(&AppState, &mut UiState) -> Result<T, DomainError>,
{
    let guard = state::lock(state);
    let mut ui = ui::lock_ui();
    apply(&guard, &mut ui).map_err(CommandError::from)
}

/// 打开预览并提示「当前未保存」。
fn preview(app: &AppHandle, request: Option<PreviewRequest>) {
    if let Some(request) = request {
        ui::toast(
            app,
            ToastKind::Warn,
            "当前未保存",
            "预览使用编辑中的内容，保存后才会写入配置。",
        );
        engine::open_preview(app, request);
    }
}

/// 把界面传来的下标收窄成 `usize`；负数按下标越界处理。
fn clamp_index(index: i64) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}
