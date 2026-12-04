//! 调度命令：读调度视图、手动暂停与恢复。

use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use crate::app::state::AppState;
use crate::app::{engine, state};
use crate::domain::model::SchedulerView;

/// 读取调度视图。
#[tauri::command]
pub fn scheduler_get(state: State<'_, Mutex<AppState>>) -> SchedulerView {
    let guard = state::lock(&state);
    guard
        .scheduler
        .view(&engine::config_of(&guard), engine::now_ms())
}

/// 手动暂停全部提醒。
#[tauri::command]
pub fn scheduler_pause(app: AppHandle) -> Option<SchedulerView> {
    engine::pause_all(&app, crate::domain::model::PauseSource::Manual);
    current(&app)
}

/// 手动恢复全部提醒；在暂停时段内恢复时，本时段不再自动暂停。
#[tauri::command]
pub fn scheduler_resume(app: AppHandle) -> Option<SchedulerView> {
    engine::resume_all(&app);
    current(&app)
}

/// 取一份当前调度视图。
fn current(app: &AppHandle) -> Option<SchedulerView> {
    let manager = app.try_state::<Mutex<AppState>>()?;
    let guard = state::lock(&manager);
    Some(
        guard
            .scheduler
            .view(&engine::config_of(&guard), engine::now_ms()),
    )
}
