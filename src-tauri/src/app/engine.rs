//! 后台心跳与动作分发。
//!
//! 每秒推进一次：暂停时段 → 会话计时 → 调度到点 → 提示条到期 → 广播视图 → 刷新托盘。
//! 所有需要副作用的地方（开窗、提示条、暂停）都在这里执行，`domain` 只返回事件。

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::app::state::{self, AppState, CARD_FALLBACK, TOAST_FALLBACK};
use crate::app::store::{SharedStore, all_domains};
use crate::app::windows;
use crate::app::{autostart, events, hotkeys, library_scan, media, tray};
use crate::domain::model::{
    AppConfig, Library, PauseSource, PreviewRequest, Reminder, SessionForm, SessionKind,
    SessionView, ToastConfig, ToastKind,
};
use crate::domain::scheduler::{FirePlan, SchedulerEvent};
use crate::domain::session::SessionEffect;

/// 当前毫秒时间戳（本地时区语义）。
pub fn now_ms() -> i64 {
    chrono::Local::now().timestamp_millis()
}

/// 取一份已生效设置；共享数据还没初始化时用默认值兜底。
pub fn config_of(state: &AppState) -> AppConfig {
    state
        .store
        .data()
        .map(|data| data.config_applied.clone())
        .unwrap_or_default()
}

/// 内部简写，避免每处都写全名。
fn applied_config(state: &AppState) -> AppConfig {
    config_of(state)
}

/// 内部简写，避免每处都写全名。
fn reminders(state: &AppState) -> Vec<Reminder> {
    reminder_list(state)
}

/// 内部简写，避免每处都写全名。
fn library(state: &AppState) -> Library {
    library_of(state)
}

/// 当前会话视图，供命令直接返回给前端。
pub fn session_snapshot(app: &AppHandle) -> Option<crate::domain::model::SessionView> {
    let manager = app.try_state::<Mutex<AppState>>()?;
    let guard = state::lock(&manager);
    Some(session_view_of(&guard))
}

/// 组装会话视图，并注入当前白噪音库；命令与心跳共用，避免两处注入逻辑分叉。
pub(crate) fn session_view_of(guard: &AppState) -> SessionView {
    let mut view = guard.session.view(guard.scheduler.is_paused());
    view.noises = guard.noise.items.clone();
    view.noise_default_id = guard.noise.default_id.clone();
    view
}

/// 取提醒列表；未初始化时为空。
pub fn reminder_list(state: &AppState) -> Vec<Reminder> {
    state
        .store
        .data()
        .map(|data| data.reminders_saved.clone())
        .unwrap_or_default()
}

/// 取内容库；未初始化时为空库。
pub fn library_of(state: &AppState) -> Library {
    state
        .store
        .data()
        .map(|data| data.library.clone())
        .unwrap_or(Library {
            items: Vec::new(),
            default_video_id: None,
        })
}

/// 启动心跳：存档已在 `setup` 前段恢复，这里只做开机自启同步、内容扫描与每秒推进。
pub fn start(app: &AppHandle) {
    // 开机自启以磁盘里的已生效设置为准：删档后由默认种子恢复时同样按种子设置
    // 同步，避免拿运行期默认值擅改用户注册表。
    if let Some(manager) = app.try_state::<Mutex<AppState>>() {
        let auto_start = state::lock(&manager)
            .store
            .data()
            .map(|data| data.config_applied.auto_start);
        if let Some(auto_start) = auto_start {
            autostart::sync_from_config(auto_start);
        }
    }
    // 内容库来自内容目录扫描：存档恢复后立即扫一次；首次启动还没初始化时
    // `data_init` 会再触发一次。
    library_scan::spawn(app);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            ticker.tick().await;
            tick_once(&handle);
        }
    });
}

/// 从配置目录（`<root>/config`）恢复六个共享域。
///
/// 从配置目录（`config/`）恢复六个共享域，供 `setup` 前段调用。
///
/// 没有完整存档时用 [`crate::domain::seed`] 的默认数据播种并立即落盘，保证首次
/// 启动就有存档；恢复成功后按最新设置重绑热键、重排提醒，并刷新托盘。
pub fn restore_shared(app: &AppHandle) {
    restore_from_disk(app);
}

fn restore_from_disk(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let loaded = match SharedStore::load_from() {
        Ok(loaded) => loaded,
        Err(err) => {
            eprintln!("[app] 读取存档失败，保持未初始化：{err}");
            return;
        }
    };
    let seeded = loaded.is_none();
    let data = loaded.unwrap_or_else(crate::domain::seed::shared);
    apply_restored(app, &manager, data, seeded);
}

/// 把恢复（或播种）的数据写进状态；播种时立刻写出全部域，避免首启无存档。
fn apply_restored(
    app: &AppHandle,
    manager: &tauri::State<'_, Mutex<AppState>>,
    data: crate::domain::model::SharedData,
    seeded: bool,
) {
    let (_, written) = state::lock(manager).store.init(data);
    if !written {
        return;
    }
    if seeded {
        save_seed(manager);
    }
    after_data_changed(app, &all_domains());
}

/// 首次播种落盘：六个域一次写全；失败只告警，界面仍可用内存数据。
fn save_seed(manager: &tauri::State<'_, Mutex<AppState>>) {
    if let Err(err) = state::lock(manager).store.save_domains(&all_domains()) {
        eprintln!("[app] 首次播种落盘失败：{err}");
    }
}

/// 推进一次心跳。
pub fn tick_once(app: &AppHandle) {
    let now = now_ms();
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let (session_effects, scheduler_effects, metrics, toasts_changed) = {
        let mut guard = state::lock(&manager);
        let config = applied_config(&guard);
        let list = reminders(&guard);
        let lib = library(&guard);

        let mut scheduler_effects: Vec<SchedulerEvent> = Vec::new();
        let session_effects = guard.session.tick(&config, &list, &lib, now);

        let blocked = guard.scheduler.is_paused() || guard.session.is_locked();
        if !blocked {
            let card_open = guard.session.is_card_open();
            scheduler_effects.extend(guard.scheduler.tick(&list, &config, now, card_open));
        }
        // 只有真的到期删条或队列由空变非空才广播，避免每秒空发一次。
        let was_empty = guard.toasts.is_empty();
        let expired = guard.toasts.expire(now);
        let toasts_changed = expired || (was_empty && !guard.toasts.is_empty());
        let session_view = session_view_of(&guard);
        let scheduler_view = guard.scheduler.view(&config, now);
        let changed_session = session_view != guard.last_session;
        let changed_scheduler = scheduler_view != guard.last_scheduler;
        guard.last_session = session_view.clone();
        guard.last_scheduler = scheduler_view.clone();
        (
            session_effects,
            scheduler_effects,
            (
                session_view,
                scheduler_view,
                changed_session,
                changed_scheduler,
            ),
            toasts_changed,
        )
    };

    apply_session_effects(app, session_effects, now);
    apply_scheduler_effects(app, scheduler_effects);
    if let Some(manager) = app.try_state::<Mutex<AppState>>() {
        let view = session_view_of(&state::lock(&manager));
        sync_popup_audio(app, &view);
    }

    // 队列空了、窗口当前可见时才收起提示条窗口，避免留下一块透明窗口挡住鼠标。
    let empty = app
        .try_state::<Mutex<AppState>>()
        .map(|manager| state::lock(&manager).toasts.is_empty())
        .unwrap_or(true);
    if empty
        && let Some(window) = app.get_webview_window(windows::TOAST_LABEL)
        && matches!(window.is_visible(), Ok(true))
    {
        windows::hide_window(app, windows::TOAST_LABEL);
    }

    let (session_view, scheduler_view, changed_session, changed_scheduler) = metrics;
    if changed_session {
        broadcast(app, events::SESSION_CHANGED, &session_view);
    }
    if changed_scheduler {
        broadcast(app, events::SCHEDULER_CHANGED, &scheduler_view);
    }
    if toasts_changed {
        broadcast_toasts(app);
    }
    tray::refresh(app);
}

/// 广播一个事件到全部窗口。
pub fn broadcast<T: serde::Serialize + Clone>(app: &AppHandle, name: &str, payload: &T) {
    if let Err(err) = app.emit(name, payload.clone()) {
        eprintln!("[engine] 广播事件失败 {name}：{err}");
    }
}

/// 广播提示条队列。
pub fn broadcast_toasts(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let list = {
        let guard = state::lock(&manager);
        guard.toasts.list()
    };
    broadcast(app, events::TOAST_CHANGED, &list);
}

/// 推一条提示条并广播。
pub fn push_toast(app: &AppHandle, cfg: ToastConfig) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        guard.toasts.push(cfg, now_ms());
    }
    broadcast_toasts(app);
}

/// 执行会话副作用。
pub fn apply_session_effects(app: &AppHandle, effects: Vec<SessionEffect>, now: i64) {
    for effect in effects {
        match effect {
            SessionEffect::OpenCard {
                label,
                form,
                position,
            } => {
                let size = card_size(app);
                windows::show_card(app, &label, form, position, size);
            }
            SessionEffect::CloseCard { label } => windows::hide_window(app, &label),
            SessionEffect::OpenLock => windows::show_lock(app),
            SessionEffect::CloseLock => {
                windows::hide_window(app, windows::LOCK_LABEL);
                show_toasts_positioned(app);
            }
            SessionEffect::Toast { kind, title, body } => push_toast(
                app,
                ToastConfig {
                    kind: Some(kind),
                    title,
                    body: Some(body),
                    sticky: None,
                    action_label: None,
                    action_act: None,
                    action_args: None,
                },
            ),
            SessionEffect::PauseAll => pause_all(app, PauseSource::Stage),
            SessionEffect::ResumeStage => resume_stage(app),
            SessionEffect::Reschedule { reminder_id } => reschedule_one(app, &reminder_id, now),
            SessionEffect::Snooze {
                reminder_id,
                minutes,
            } => snooze_one(app, &reminder_id, minutes, now),
            SessionEffect::Cue { start } => {
                let config = app
                    .try_state::<Mutex<AppState>>()
                    .map(|manager| config_of(&state::lock(&manager)))
                    .unwrap_or_default();
                let kind = if start {
                    media::CueKind::Start
                } else {
                    media::CueKind::End
                };
                if let Err(err) = media::play_cue(&config, kind) {
                    eprintln!("[audio] 提示音播放失败：{err}");
                }
            }
        }
    }
}

/// 同步弹窗提醒的背景音乐：卡片打开时按提醒设置播放，关闭时停止。
///
/// 用签名避免每秒心跳重启音频；锁屏形态交给播放器命令管理，不在这里处理。
fn sync_popup_audio(app: &AppHandle, view: &SessionView) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let (card, config, noise, previous) = {
        let guard = state::lock(&manager);
        (
            view.card.clone(),
            config_of(&guard),
            guard.noise.clone(),
            guard.popup_audio.clone(),
        )
    };
    if view.kind != SessionKind::Popup {
        if previous.is_some() {
            media::stop_white_noise();
            state::lock(&manager).popup_audio = None;
        }
        return;
    }
    let Some(card) = card else {
        return;
    };
    if !card.noise_enabled {
        if previous.is_some() {
            media::stop_white_noise();
            state::lock(&manager).popup_audio = None;
        }
        return;
    }
    let picked = match card.noise_id.as_str() {
        "" | "default" => noise.default_id.clone(),
        crate::domain::pick::NOISE_RANDOM => {
            let count = noise.items.len();
            if count == 0 {
                return;
            }
            let index = rand::random_range(0..count);
            noise.items[index].id.clone()
        }
        id => id.to_string(),
    };
    let signature = format!("{}|{}|{}", card.reminder_id, picked, config.volume);
    if previous.as_deref() == Some(signature.as_str()) {
        return;
    }
    let file = noise
        .items
        .iter()
        .find(|item| item.id == picked)
        .map(|item| std::path::PathBuf::from(&item.src));
    match media::start_white_noise(config.volume, file.as_deref()) {
        Ok(()) => state::lock(&manager).popup_audio = Some(signature),
        Err(err) => eprintln!("[audio] 弹窗提醒背景音乐播放失败：{err}"),
    }
}

/// 执行调度副作用。
fn apply_scheduler_effects(app: &AppHandle, effects: Vec<SchedulerEvent>) {
    let now = now_ms();
    for effect in effects {
        match effect {
            SchedulerEvent::Fire { reminder_id, plan } => fire(app, &reminder_id, plan, now),
            SchedulerEvent::Missed { reminder_id } => {
                eprintln!("[engine] 提醒 {reminder_id} 已过期，本次跳过");
            }
            SchedulerEvent::WindowPauseStarted { pause_to } => push_toast(
                app,
                ToastConfig {
                    kind: Some(ToastKind::Ok),
                    title: "已开始暂停全部提醒".into(),
                    body: Some(format!("所有弹窗、锁屏与提醒暂停到 {pause_to}。")),
                    sticky: None,
                    action_label: None,
                    action_act: None,
                    action_args: None,
                },
            ),
            SchedulerEvent::WindowPauseEnded => push_toast(
                app,
                ToastConfig {
                    kind: Some(ToastKind::Ok),
                    title: "暂停时段结束".into(),
                    body: Some("提醒已按原计划恢复。".into()),
                    sticky: None,
                    action_label: None,
                    action_act: None,
                    action_args: None,
                },
            ),
            SchedulerEvent::Rescheduled => {}
        }
    }
}

/// 到点：按计划打开预提醒、锁屏或弹窗卡。
fn fire(app: &AppHandle, reminder_id: &str, plan: FirePlan, now: i64) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let effects = {
        let mut guard = state::lock(&manager);
        let config = applied_config(&guard);
        let list = reminders(&guard);
        let lib = library(&guard);
        let Some(reminder) = list.iter().find(|entry| entry.id == reminder_id).cloned() else {
            return;
        };
        let mut last_random = guard.scheduler.last_random_bg.clone();
        let effects =
            guard
                .session
                .open_from_fire(plan, &reminder, &config, &lib, &mut last_random, now);
        guard.scheduler.last_random_bg = last_random;
        effects
    };
    apply_session_effects(app, effects, now);
    sync_views(app);
}

/// 打开一次正式锁屏（托盘的「开始健康锁屏」与立即锁屏热键）。
pub fn start_formal_lock(app: &AppHandle, reminder_id: Option<&str>) {
    let now = now_ms();
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let effects = {
        let mut guard = state::lock(&manager);
        if guard.session.is_locked() {
            return;
        }
        let config = applied_config(&guard);
        let list = reminders(&guard);
        let lib = library(&guard);
        let reminder = reminder_id
            .and_then(|id| list.iter().find(|entry| entry.id == id).cloned())
            .or_else(|| {
                list.iter()
                    .filter(|entry| {
                        entry.enabled && entry.kind == crate::domain::model::ReminderKind::Lock
                    })
                    .min_by(|left, right| left.id.cmp(&right.id))
                    .cloned()
            })
            .or_else(|| list.first().cloned());
        let request = PreviewRequest {
            kind: SessionKind::Lock,
            form: None,
            reminder,
            reminder_id: None,
            item_id: None,
        };
        match guard
            .session
            .open_preview(&request, &config, &list, &lib, now)
        {
            Ok(effects) => effects,
            Err(err) => {
                eprintln!("[engine] 打开锁屏失败：{}", err.message);
                Vec::new()
            }
        }
    };
    apply_session_effects(app, effects, now);
    sync_views(app);
}

/// 打开一次预览会话（提醒管理与内容库的预览入口都用它）。
pub fn open_preview(app: &AppHandle, request: PreviewRequest) {
    let now = now_ms();
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let outcome = {
        let mut guard = state::lock(&manager);
        let config = applied_config(&guard);
        let list = reminders(&guard);
        let lib = library(&guard);
        guard
            .session
            .open_preview(&request, &config, &list, &lib, now)
    };
    match outcome {
        Ok(effects) => apply_session_effects(app, effects, now),
        Err(err) => push_toast(
            app,
            ToastConfig {
                kind: Some(ToastKind::Warn),
                title: err.message.clone(),
                body: None,
                sticky: None,
                action_label: None,
                action_act: None,
                action_args: None,
            },
        ),
    }
    sync_views(app);
}

/// 手动暂停。
pub fn pause_all(app: &AppHandle, source: PauseSource) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let changed = {
        let mut guard = state::lock(&manager);
        guard.scheduler.pause(source)
    };
    if changed && source == PauseSource::Stage {
        push_toast(
            app,
            ToastConfig {
                kind: Some(ToastKind::Ok),
                title: "已暂停全部提醒".into(),
                body: Some("全屏播放期间弹窗与锁屏不会打断，退出全屏后自动恢复。".into()),
                sticky: None,
                action_label: None,
                action_act: None,
                action_args: None,
            },
        );
    }
    sync_views(app);
}

/// 解除全屏来源的暂停。
pub fn resume_stage(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        guard.scheduler.resume(Some(PauseSource::Stage));
    }
    sync_views(app);
}

/// 手动切换暂停与恢复（托盘菜单与热键共用）。
pub fn toggle_pause(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        if guard.scheduler.is_paused() {
            guard.scheduler.resume_by_user();
        } else {
            guard.scheduler.pause(PauseSource::Manual);
        }
    }
    sync_views(app);
}

/// 手动恢复（任务栏胶囊语义：恢复全部来源）。
pub fn resume_all(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        guard.scheduler.resume_by_user();
    }
    sync_views(app);
}

/// 按提醒 id 重排下一次触发。
fn reschedule_one(app: &AppHandle, reminder_id: &str, now: i64) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        let list = reminders(&guard);
        let config = applied_config(&guard);
        if let Some(reminder) = list.iter().find(|entry| entry.id == reminder_id) {
            guard.scheduler.cancel_lock(reminder, &config, now);
        }
    }
    sync_views(app);
}

/// 稍后提醒。
fn snooze_one(app: &AppHandle, reminder_id: &str, minutes: u32, now: i64) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    {
        let mut guard = state::lock(&manager);
        guard.scheduler.snooze(reminder_id, minutes, now);
    }
    sync_views(app);
}

/// 同步会话与调度视图，命令与心跳都调它。
pub fn sync_views(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let (session_view, scheduler_view) = {
        let mut guard = state::lock(&manager);
        let config = applied_config(&guard);
        let session_view = session_view_of(&guard);
        let scheduler_view = guard.scheduler.view(&config, now_ms());
        guard.last_session = session_view.clone();
        guard.last_scheduler = scheduler_view.clone();
        (session_view, scheduler_view)
    };
    sync_popup_audio(app, &session_view);
    broadcast(app, events::SESSION_CHANGED, &session_view);
    broadcast(app, events::SCHEDULER_CHANGED, &scheduler_view);
    tray::refresh(app);
}

/// 托盘菜单项的动作分发。
pub fn handle_tray_item(app: &AppHandle, id: &str) {
    match id {
        "settings" | "board" | "today" => windows::show_main(app, id),
        "lock" => start_formal_lock(app, None),
        "pause" => toggle_pause(app),
        // 页面预览已从托盘菜单移除；旧 id 直接忽略，避免真机用例误报未知项。
        "preview" | "preview-popup" | "preview-prelock" | "preview-lock" => {}
        "quit" => confirm_quit(app),
        _ => eprintln!("[engine] 未知托盘项：{id}"),
    }
}

/// 退出确认框：确认后直接退出进程。
fn confirm_quit(app: &AppHandle) {
    let handle = app.clone();
    app.dialog()
        .message("退出后托盘图标、全局热键和提醒引擎都会停止。")
        .title("退出程序")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "退出".into(),
            "取消".into(),
        ))
        .show(move |confirmed| {
            if confirmed {
                handle.exit(0);
            }
        });
}

/// 快捷键的动作分发，含生效条件。
pub fn handle_hotkey(app: &AppHandle, key: &str) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let (locked, page_open) = {
        let guard = state::lock(&manager);
        (
            guard.session.is_locked(),
            guard.session.is_card_open()
                && guard.session.view(false).form == SessionForm::Fullscreen,
        )
    };
    if locked {
        // 退出方式只保留点击按钮，热键不再用于退出锁屏。
        return;
    }
    if page_open {
        return;
    }
    match key {
        "lock" => start_formal_lock(app, None),
        "pause" => toggle_pause(app),
        "board" => toggle_main(app, "board"),
        "task" => toggle_main(app, "today"),
        "settings" => toggle_main(app, "settings"),
        other => eprintln!("[engine] 未知热键分组：{other}"),
    }
}

/// 主窗口热键的切换语义：已可见则隐藏，否则显示并聚焦。
///
/// 隐藏走 [`windows::hide_window`]，不发「已最小化到托盘」提示条，因为这是
/// 用户主动按键收起窗口，不需要再提示去哪里找回。
fn toggle_main(app: &AppHandle, label: &str) {
    let visible = app
        .get_webview_window(label)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    if visible {
        windows::hide_window(app, label);
    } else {
        windows::show_main(app, label);
    }
}

/// 唤醒：先跑一次心跳，再打开今日任务。
pub fn on_resume(app: &AppHandle) {
    tick_once(app);
    windows::show_main(app, "today");
}

/// 热键冲突的提示条。
pub fn notify_hotkey_conflict(app: &AppHandle, combo: &str) {
    push_toast(
        app,
        ToastConfig {
            kind: Some(ToastKind::Warn),
            title: format!("热键 {combo} 已被其它程序占用"),
            body: Some("请在设置中心常规页换一个组合键。".into()),
            sticky: None,
            action_label: None,
            action_act: None,
            action_args: None,
        },
    );
}

/// 共享数据提交后的联动：重排、重绑热键、刷新托盘。
pub fn after_data_changed(app: &AppHandle, changed: &[String]) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let settings_changed = changed.iter().any(|name| name == "settings");
    let (config, hotkeys_changed, auto_start_changed) = {
        let mut guard = state::lock(&manager);
        let config = applied_config(&guard);
        let previous = guard.config_cache.as_ref();
        let hotkeys_changed = match previous {
            Some(previous) => {
                previous.lock_hotkey != config.lock_hotkey
                    || previous.pause_hotkey != config.pause_hotkey
                    || previous.board_hotkey != config.board_hotkey
                    || previous.task_hotkey != config.task_hotkey
            }
            None => true,
        };
        let auto_start_changed = match previous {
            Some(previous) => previous.auto_start != config.auto_start,
            None => true,
        };
        guard.config_cache = Some(config.clone());
        if changed
            .iter()
            .any(|name| name == "reminders" || name == "settings")
        {
            let list = reminders(&guard);
            guard.scheduler.reschedule_all(&list, &config, now_ms());
        }
        (config, hotkeys_changed, auto_start_changed)
    };
    if hotkeys_changed {
        hotkeys::rebind(app, &config);
    }
    // 已生效设置里的「开机自启」变了（保存/应用/取消/重置/首次播种）才同步注册表，
    // 需求 R02-07；改主题之类无关设置不必碰系统注册表。
    if settings_changed && auto_start_changed {
        autostart::sync_from_config(config.auto_start);
    }
    sync_views(app);
}

/// 卡片窗口尺寸：上报值优先，否则兜底。
fn card_size(app: &AppHandle) -> (f64, f64) {
    app.try_state::<Mutex<AppState>>()
        .map(|manager| {
            let guard = state::lock(&manager);
            guard.card_size.unwrap_or(CARD_FALLBACK)
        })
        .unwrap_or(CARD_FALLBACK)
}

/// 提示条尺寸：上报值优先，否则兜底。
fn toast_size(app: &AppHandle) -> (f64, f64) {
    app.try_state::<Mutex<AppState>>()
        .map(|manager| {
            let guard = state::lock(&manager);
            guard.toast_size.unwrap_or(TOAST_FALLBACK)
        })
        .unwrap_or(TOAST_FALLBACK)
}

/// 按当前落点与卡片位置重新摆放提示条窗口。
pub fn show_toasts_positioned(app: &AppHandle) {
    let (position, card) = {
        let Some(manager) = app.try_state::<Mutex<AppState>>() else {
            return;
        };
        let guard = state::lock(&manager);
        let config = applied_config(&guard);
        let view = guard.session.view(false);
        // 整屏形态铺满屏幕，不能再拿它的矩形避让，否则提示条会被摆到屏幕外。
        let card = if view.form == SessionForm::Fullscreen {
            SessionKind::None
        } else {
            guard.session.kind()
        };
        (config.position, card)
    };
    let rect = match card {
        SessionKind::Prelock => windows::card_rect(app, "prelock"),
        SessionKind::Popup => windows::card_rect(app, "popup"),
        _ => None,
    };
    windows::show_toasts(app, position, toast_size(app), rect);
}
