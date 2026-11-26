//! 会话命令：预提醒卡、弹窗卡与健康锁屏的全部动作。

use std::sync::Mutex;

use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::app::{engine, state};
use crate::domain::model::{CommandError, ExitReason, PreviewRequest, SessionView};

/// 读取当前会话。
#[tauri::command]
pub fn session_get(state: State<'_, Mutex<AppState>>) -> SessionView {
    let guard = state::lock(&state);
    guard.session.view(guard.scheduler.is_paused())
}

/// 打开预览会话（托盘子菜单、提醒管理、内容库都用它）。
#[tauri::command]
pub fn session_open_preview(app: AppHandle, request: PreviewRequest) -> Option<SessionView> {
    engine::open_preview(&app, request);
    engine::session_snapshot(&app)
}

/// 关掉当前卡片或整屏页。
#[tauri::command]
pub fn session_dismiss(app: AppHandle, state: State<'_, Mutex<AppState>>) -> Option<SessionView> {
    let effects = state::lock(&state).session.dismiss();
    finish(&app, effects)
}

/// 稍后提醒。
#[tauri::command]
pub fn session_snooze(
    app: AppHandle,
    minutes: u32,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let effects = state::lock(&state).session.snooze(minutes);
    finish(&app, effects)
}

/// 取消本次锁屏。
#[tauri::command]
pub fn session_cancel_lock(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let effects = state::lock(&state).session.cancel_lock();
    finish(&app, effects)
}

/// 现在锁屏。
#[tauri::command]
pub fn session_lock_now(app: AppHandle, state: State<'_, Mutex<AppState>>) -> Option<SessionView> {
    let now = engine::now_ms();
    let effects = {
        let mut guard = state::lock(&state);
        let config = engine::config_of(&guard);
        let list = engine::reminder_list(&guard);
        let lib = engine::library_of(&guard);
        guard.session.lock_now(&config, &list, &lib, now)
    };
    finish(&app, effects)
}

/// 暂停或继续休息计时。
#[tauri::command]
pub fn session_lock_toggle(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let now = engine::now_ms();
    let effects = state::lock(&state).session.lock_toggle(now);
    finish(&app, effects)
}

/// 拖动休息进度条。
#[tauri::command]
pub fn session_lock_seek(
    app: AppHandle,
    seconds: u32,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let now = engine::now_ms();
    let effects = state::lock(&state).session.lock_seek(seconds, now);
    finish(&app, effects)
}

/// 点了「休息完成」。
#[tauri::command]
pub fn session_lock_complete(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let now = engine::now_ms();
    let effects = {
        let mut guard = state::lock(&state);
        let config = engine::config_of(&guard);
        guard.session.lock_complete(&config, now)
    };
    finish(&app, effects)
}

/// 退出锁屏。
///
/// 参数 `reason` 是用户手势来源：`None` 表示按钮或内部退出，正式态一律放行；
/// 传了手势时由会话层按已生效的退出方式判定是否真的退出。
#[tauri::command]
pub fn session_lock_exit(
    app: AppHandle,
    reason: Option<ExitReason>,
    state: State<'_, Mutex<AppState>>,
) -> Option<SessionView> {
    let effects = {
        let mut guard = state::lock(&state);
        let config = engine::config_of(&guard);
        guard.session.lock_exit(&config, reason)
    };
    finish(&app, effects)
}

/// 舞台全屏开关。
///
/// # Errors
/// 当前不是视频画面时返回 `not-video`。
#[tauri::command]
pub fn session_stage_fullscreen(
    app: AppHandle,
    on: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<SessionView>, CommandError> {
    let effects = state::lock(&state).session.stage_fullscreen(on)?;
    Ok(finish(&app, effects))
}

/// 卡片窗口上报尺寸，用于定位与避让。
///
/// 整屏形态只需要测量，不写 `card_size`：否则下一次角落卡会先按整屏尺寸闪一下。
#[tauri::command]
pub fn session_card_fit(
    app: AppHandle,
    width: f64,
    height: f64,
    state: State<'_, Mutex<AppState>>,
) {
    let (kind, position) = {
        let mut guard = state::lock(&state);
        let config = engine::config_of(&guard);
        let view = guard.session.view(false);
        if view.form == crate::domain::model::SessionForm::Fullscreen {
            return;
        }
        guard.card_size = Some((width.max(1.0), height.max(1.0)));
        (view.kind, config.position)
    };
    let label = match kind {
        crate::domain::model::SessionKind::Prelock => "prelock",
        crate::domain::model::SessionKind::Popup => "popup",
        _ => return,
    };
    crate::app::windows::place_corner(&app, label, position, (width, height));
    engine::show_toasts_positioned(&app);
}

/// 执行副作用、同步视图并返回最新会话。
fn finish(
    app: &AppHandle,
    effects: Vec<crate::domain::session::SessionEffect>,
) -> Option<SessionView> {
    engine::apply_session_effects(app, effects, engine::now_ms());
    engine::sync_views(app);
    engine::session_snapshot(app)
}
