//! 健康锁屏的窗口内命令：视频轮播、视频进度、音量、白噪音、任务面板与休息计时转发。
//!
//! 计时、完成层、退出方式由会话状态机决定；这里只保存「这一扇锁屏窗口」的播放偏好
//! （当前视频、视频进度、音量、静音、白噪音、任务面板开合），并在会话切换时重置。
//! 每日清单的命令直接改共享域 `today`，因此今日窗口与锁屏面板看到同一份数据。

use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app::commands::{task_shared, today_cmd};
use crate::app::state::AppState;
use crate::app::{engine, media, state};
use crate::domain::model::{
    CommandError, ExitMethod, Id, LibraryItem, LockMode, LockSessionView, ToastKind,
};

/// 播放器视图变化事件，与前端 `EVENT_NAMES.playerChanged` 逐字一致。
pub const PLAYER_CHANGED: &str = "player://changed";

/// 今日清单视图变化事件，与前端 `EVENT_NAMES.todayChanged` 逐字一致。
pub const TODAY_CHANGED: &str = "today://changed";

/// 健康锁屏（播放器）视图，字段与前端 `PlayerView` 一致。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    /// 锁屏是否打开。
    pub open: bool,
    /// 是否为预览模式。
    pub preview: bool,
    /// 内容模式。
    pub mode: LockMode,
    /// 顶部小标题。
    pub kicker: String,
    /// 顶部时间文案。
    pub when: String,
    /// 主标题。
    pub title: String,
    /// 正文。
    pub body: String,
    /// 封面图。
    pub img: String,
    /// 背景图。
    pub bg: String,
    /// 背景替代文本。
    pub alt: String,
    /// 媒体标题。
    pub media_title: String,
    /// 本次休息总时长，秒。
    pub duration_sec: u32,
    /// 已休息时长，秒。
    pub elapsed_sec: u32,
    /// 休息计时是否运行。
    pub playing: bool,
    /// 是否静音。
    pub muted: bool,
    /// 当前音量，0–100。
    pub volume: u8,
    /// 白噪音开关。
    pub white_noise: bool,
    /// 当前白噪音选择；`None` 表示未选择（前端展示默认声源）。
    pub noise_id: Option<String>,
    /// 是否舞台全屏。
    pub stage_fullscreen: bool,
    /// 任务面板是否展开。
    pub tasks_open: bool,
    /// 是否已进入完成层。
    pub complete: bool,
    /// 完成层标题。
    pub complete_title: String,
    /// 完成层正文。
    pub complete_text: String,
    /// 完成层自动关闭剩余秒数。
    pub auto_close_left: u32,
    /// 底部退出提示。
    pub exit_hint: String,
    /// 退出按钮文字。
    pub exit_button_text: String,
    /// 可选视频。
    pub videos: Vec<LibraryItem>,
    /// 当前视频下标。
    pub video_index: usize,
    /// 视频是否在播放。
    pub video_playing: bool,
    /// 视频总时长，秒。
    pub video_duration: u32,
    /// 视频进度，秒。
    pub video_elapsed: u32,
    /// 当前视频是否有真实文件。
    pub video_has_file: bool,
    /// 退出方式。
    pub exit_method: ExitMethod,
    /// 休息开始提示音开关。
    pub cue_start: bool,
    /// 休息结束提示音开关。
    pub cue_end: bool,
    /// 提示音音量。
    pub cue_volume: u8,
}

impl PlayerView {
    /// 会话没有锁屏时的关闭态；音量取已生效设置的默认音量。
    fn closed(volume: u8) -> Self {
        Self {
            open: false,
            preview: false,
            mode: LockMode::Video,
            kicker: String::new(),
            when: String::new(),
            title: String::new(),
            body: String::new(),
            img: String::new(),
            bg: String::new(),
            alt: String::new(),
            media_title: String::new(),
            duration_sec: 0,
            elapsed_sec: 0,
            playing: false,
            muted: false,
            volume,
            white_noise: false,
            noise_id: None,
            stage_fullscreen: false,
            tasks_open: true,
            complete: false,
            complete_title: String::new(),
            complete_text: String::new(),
            auto_close_left: 0,
            exit_hint: String::new(),
            exit_button_text: String::new(),
            videos: Vec::new(),
            video_index: 0,
            video_playing: false,
            video_duration: 0,
            video_elapsed: 0,
            video_has_file: false,
            exit_method: ExitMethod::Button,
            cue_start: true,
            cue_end: true,
            cue_volume: 60,
        }
    }
}

/// 一扇锁屏窗口的本地播放偏好；会话切换时按新锁屏重置。
#[derive(Debug, Clone)]
struct PlayerLocal {
    /// 是否已用已生效设置初始化过默认音量。
    initialized: bool,
    /// 上一次是否处于打开状态，用于识别新锁屏。
    open: bool,
    /// 当前会话签名（标题、总时长、是否预览），变化即视为新锁屏。
    signature: Option<(String, u32, bool)>,
    /// 当前音量。
    volume: u8,
    /// 是否静音。
    muted: bool,
    /// 白噪音开关。
    white_noise: bool,
    /// 当前白噪音选择；`None` 表示未选择。
    noise_id: Option<String>,
    /// 任务面板是否展开。
    tasks_open: bool,
    /// 当前视频下标。
    video_index: usize,
    /// 视频是否在播放。
    video_playing: bool,
    /// 视频进度，秒。
    video_elapsed: u32,
}

impl Default for PlayerLocal {
    fn default() -> Self {
        Self {
            initialized: false,
            open: false,
            signature: None,
            volume: 60,
            muted: false,
            white_noise: false,
            noise_id: None,
            tasks_open: true,
            video_index: 0,
            video_playing: false,
            video_elapsed: 0,
        }
    }
}

/// 进程内唯一的锁屏窗口播放偏好。
static PLAYER: LazyLock<Mutex<PlayerLocal>> = LazyLock::new(|| Mutex::new(PlayerLocal::default()));

/// 取播放偏好锁；锁中毒时继续用内部数据。
fn player_local() -> std::sync::MutexGuard<'static, PlayerLocal> {
    PLAYER.lock().unwrap_or_else(|poison| {
        eprintln!("[player] PlayerLocal 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 当前会话里的锁屏数据。
fn lock_of(state: &AppState) -> Option<LockSessionView> {
    state.session.view(state.scheduler.is_paused()).lock
}

/// 已生效设置里的默认音量。
fn config_volume(state: &AppState) -> u8 {
    engine::config_of(state).volume
}

/// 按会话同步本地偏好：新锁屏重置视频位置与音量，会话关闭时停掉白噪音。
fn sync_local(
    local: &mut PlayerLocal,
    lock: Option<&LockSessionView>,
    fallback_volume: u8,
    noise_file: Option<&std::path::Path>,
) {
    if !local.initialized {
        local.volume = fallback_volume;
        local.initialized = true;
    }
    let Some(view) = lock else {
        if local.white_noise {
            media::stop_white_noise();
        }
        local.open = false;
        local.signature = None;
        local.white_noise = false;
        local.video_index = 0;
        local.video_playing = false;
        local.video_elapsed = 0;
        return;
    };

    let signature = (view.title.clone(), view.duration_sec, view.preview);
    let is_new = !local.open || local.signature.as_ref() != Some(&signature);
    if is_new {
        if local.white_noise {
            media::stop_white_noise();
        }
        local.volume = view.volume;
        local.muted = view.volume == 0;
        local.noise_id = None;
        // 进入锁屏时按提醒自身的设置自动开背景音乐（需求：要按它的设置播放）。
        local.white_noise = view.noise_enabled;
        if view.noise_enabled {
            let picked = if view.noise_id.is_empty() {
                None
            } else {
                Some(view.noise_id.as_str())
            };
            local.noise_id = picked.map(str::to_string);
        }
        if local.white_noise {
            let volume = if local.muted { 0 } else { local.volume };
            if let Err(err) = media::start_white_noise(volume, noise_file) {
                eprintln!("[audio] 背景音乐自动播放失败：{err}");
            }
        }
        local.video_index = 0;
        // 锁屏进入时不自动播放视频（含预览模式），由用户点画面或播放按钮起播。
        local.video_playing = false;
        local.video_elapsed = 0;
    }
    local.open = true;
    local.signature = Some(signature);
    if view.videos.is_empty() {
        local.video_index = 0;
        local.video_playing = false;
        local.video_elapsed = 0;
    } else if local.video_index >= view.videos.len() {
        local.video_index = view.videos.len() - 1;
    }
}

/// 把本地偏好叠加到会话锁屏数据上，得到前端要的播放器视图。
fn render(local: &PlayerLocal, lock: Option<&LockSessionView>) -> PlayerView {
    let Some(view) = lock else {
        let mut closed = PlayerView::closed(local.volume);
        closed.muted = local.muted;
        closed.tasks_open = local.tasks_open;
        return closed;
    };
    let current = view.videos.get(local.video_index);
    PlayerView {
        open: true,
        preview: view.preview,
        mode: view.mode,
        kicker: view.kicker.clone(),
        when: view.when.clone(),
        title: view.title.clone(),
        body: view.body.clone(),
        img: view.img.clone(),
        bg: view.bg.clone(),
        alt: view.alt.clone(),
        media_title: view.media_title.clone(),
        duration_sec: view.duration_sec,
        elapsed_sec: view.elapsed_sec,
        playing: view.playing,
        muted: local.muted,
        volume: local.volume,
        white_noise: local.white_noise,
        noise_id: local.noise_id.clone(),
        stage_fullscreen: view.stage_fullscreen,
        tasks_open: local.tasks_open,
        complete: view.complete,
        complete_title: view.complete_title.clone(),
        complete_text: view.complete_text.clone(),
        auto_close_left: view.auto_close_left,
        exit_hint: view.exit_hint.clone(),
        exit_button_text: view.exit_button_text.clone(),
        videos: view.videos.clone(),
        video_index: local.video_index,
        video_playing: local.video_playing,
        video_duration: current.map_or(0, |item| item.duration),
        video_elapsed: local.video_elapsed,
        video_has_file: current.is_some_and(|item| !item.src.is_empty()),
        exit_method: view.exit_method,
        cue_start: view.cue_start,
        cue_end: view.cue_end,
        cue_volume: view.cue_volume,
    }
}

/// 读取并同步当前播放器视图。
fn current(state: &AppState) -> PlayerView {
    let lock = lock_of(state);
    let mut local = player_local();
    let file = noise_file_of(state, local.noise_id.as_deref());
    sync_local(&mut local, lock.as_ref(), config_volume(state), file.as_deref());
    render(&local, lock.as_ref())
}

/// 同步后对本地偏好执行一次修改，再渲染视图。
fn mutate(state: &AppState, change: impl FnOnce(&mut PlayerLocal, &PlayerView)) -> PlayerView {
    let lock = lock_of(state);
    let mut local = player_local();
    let file = noise_file_of(state, local.noise_id.as_deref());
    sync_local(&mut local, lock.as_ref(), config_volume(state), file.as_deref());
    let base = render(&local, lock.as_ref());
    change(&mut local, &base);
    if let Some(view) = lock.as_ref()
        && !view.videos.is_empty()
    {
        local.video_index = local.video_index.min(view.videos.len() - 1);
    }
    render(&local, lock.as_ref())
}

/// 由声源 id 解析出背景音乐文件路径。
///
/// `None` 或 `default` 表示跟随默认声源；`random-noise` 不在固定播放时使用。
/// 找不到对应条目时返回 `None`，由媒体层退回合成白噪音。
fn noise_file_of(state: &AppState, picked: Option<&str>) -> Option<std::path::PathBuf> {
    let id = match picked {
        None | Some("default") => state.noise.default_id.as_str(),
        Some(value) => value,
    };
    if id.is_empty() {
        return None;
    }
    state
        .noise
        .items
        .iter()
        .find(|item| item.id == id)
        .map(|item| std::path::PathBuf::from(&item.src))
}

/// 广播播放器视图。
fn publish(app: &AppHandle, view: &PlayerView) {
    engine::broadcast(app, PLAYER_CHANGED, view);
}

/// 把「秒」或「百分比」换算成目标秒数；百分比达到 99.5 视为终点。
fn target_seconds(seconds: Option<f64>, percent: Option<f64>, duration: u32) -> u32 {
    let total = f64::from(duration);
    if let Some(value) = seconds.filter(|value| value.is_finite()) {
        return value.clamp(0.0, total).round() as u32;
    }
    let percent = percent.filter(|value| value.is_finite()).unwrap_or(0.0);
    if percent >= 99.5 {
        return duration;
    }
    ((total * percent) / 100.0).clamp(0.0, total).round() as u32
}

/// 切换当前视频：从头播放，时长与「是否有真实文件」随条目变化。
fn select_video(local: &mut PlayerLocal, view: &PlayerView, index: usize) {
    if view.videos.get(index).is_none() {
        return;
    }
    local.video_index = index;
    local.video_elapsed = 0;
    local.video_playing = true;
}

/// 读取当前播放器视图。
#[tauri::command(rename = "player.get")]
pub fn player_get(state: State<'_, Mutex<AppState>>) -> PlayerView {
    let guard = state::lock(&state);
    current(&guard)
}

/// 展开或收起今日任务面板。
#[tauri::command(rename = "p-tasks-toggle")]
pub fn p_tasks_toggle(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        mutate(&guard, |local, _| local.tasks_open = !local.tasks_open)
    };
    publish(&app, &view);
    view
}

/// 勾选或取消一条今日任务，并同步今日窗口。
#[tauri::command(rename = "p-task-toggle")]
pub fn p_task_toggle(app: AppHandle, id: Id, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    if let Err(err) = with_today(&app, |items| today_cmd::op_toggle(items, &id)) {
        eprintln!("[player] 勾选今日任务失败：{}", err.message);
    }
    publish(&app, &view);
    view
}

/// 往今日清单末尾追加一条一级任务，并同步今日窗口。
#[tauri::command(rename = "p-task-add")]
pub fn p_task_add(app: AppHandle, title: String, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    let trimmed = title.clone();
    if !trimmed.trim().is_empty()
        && let Err(err) = with_today(&app, |items| today_cmd::op_add(items, &trimmed))
    {
        eprintln!("[player] 添加今日任务失败：{}", err.message);
    }
    publish(&app, &view);
    view
}

/// 删除一条今日任务及其子任务，并弹「已删除」提示条。
#[tauri::command(rename = "p-task-del")]
pub fn p_task_del(app: AppHandle, id: Id, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    let removed = with_today(&app, |items| {
        let Some(index) = task_shared::index_of(items, &id) else {
            return Ok(None);
        };
        let title = items[index].title.clone();
        let extra = today_cmd::op_remove(items, &id)?;
        Ok(Some((title, extra)))
    });
    match removed {
        Ok(Some((title, extra))) => {
            let body = if extra > 0 {
                format!("{title} 及 {extra} 个子任务")
            } else {
                title
            };
            task_shared::toast(&app, Some(ToastKind::Warn), "已删除", body);
        }
        Ok(None) => {}
        Err(err) => eprintln!("[player] 删除今日任务失败：{}", err.message),
    }
    publish(&app, &view);
    view
}

/// 切换视频预览条上的当前视频。
#[tauri::command(rename = "carousel-go")]
pub fn carousel_go(app: AppHandle, index: i64, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        if index >= 0 {
            mutate(&guard, |local, base| {
                select_video(local, base, index as usize);
            })
        } else {
            current(&guard)
        }
    };
    publish(&app, &view);
    view
}

/// 播放或暂停当前视频；播放到结尾时从头开始。
#[tauri::command(rename = "p-toggle")]
pub fn p_toggle(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        mutate(&guard, |local, base| {
            local.video_playing = !local.video_playing;
            if local.video_playing && local.video_elapsed >= base.video_duration {
                local.video_elapsed = 0;
            }
        })
    };
    publish(&app, &view);
    view
}

/// 读取视频列表；视图本身即列表来源。
#[tauri::command(rename = "video-list")]
pub fn video_list(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    publish(&app, &view);
    view
}

/// 关闭全部视频面板；面板开合是界面状态，这里只回一份最新视图。
#[tauri::command(rename = "video-picker-close")]
pub fn video_picker_close(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    publish(&app, &view);
    view
}

/// 随机换一段视频；只有一段时重播这一段。
#[tauri::command(rename = "video-picker-random")]
pub fn video_picker_random(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        mutate(&guard, |local, base| {
            let count = base.videos.len();
            if count == 0 {
                return;
            }
            let mut index = if count == 1 {
                0
            } else {
                let picked = rand::random_range(0..count);
                if picked == local.video_index {
                    (picked + 1) % count
                } else {
                    picked
                }
            };
            if index == local.video_index && count > 1 {
                index = (index + 1) % count;
            }
            select_video(local, base, index);
        })
    };
    publish(&app, &view);
    view
}

/// 从全部视频面板里挑一段。
#[tauri::command(rename = "video-picker-pick")]
pub fn video_picker_pick(
    app: AppHandle,
    index: i64,
    state: State<'_, Mutex<AppState>>,
) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        if index >= 0 {
            mutate(&guard, |local, base| {
                select_video(local, base, index as usize)
            })
        } else {
            current(&guard)
        }
    };
    publish(&app, &view);
    view
}

/// 暂停或继续整段休息计时；转发给会话状态机。
#[tauri::command(rename = "player-toggle")]
pub fn player_toggle(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let now = engine::now_ms();
    let effects = state::lock(&state).session.lock_toggle(now);
    engine::apply_session_effects(&app, effects, now);
    engine::sync_views(&app);
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    publish(&app, &view);
    view
}

/// 开关静音；白噪音音量跟随。
#[tauri::command(rename = "player-mute")]
pub fn player_mute(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let picked = player_local().noise_id.clone();
    let (view, file) = {
        let guard = state::lock(&state);
        let file = noise_file_of(&guard, picked.as_deref());
        let view = mutate(&guard, |local, _| local.muted = !local.muted);
        (view, file)
    };
    let _ = media::set_white_noise_volume(if view.muted { 0 } else { view.volume }, file.as_deref());
    publish(&app, &view);
    view
}

/// 调整本次音量；调到 0 自动静音，白噪音音量跟随。
#[tauri::command(rename = "player-volume")]
pub fn player_volume(
    app: AppHandle,
    volume: Option<f64>,
    state: State<'_, Mutex<AppState>>,
) -> PlayerView {
    let picked = player_local().noise_id.clone();
    let (view, file) = {
        let guard = state::lock(&state);
        let file = noise_file_of(&guard, picked.as_deref());
        let view = mutate(&guard, |local, base| {
            let value = volume
                .filter(|value| value.is_finite())
                .unwrap_or(f64::from(base.volume));
            local.volume = value.clamp(0.0, 100.0).round() as u8;
            local.muted = local.volume == 0;
        });
        (view, file)
    };
    let _ = media::set_white_noise_volume(if view.muted { 0 } else { view.volume }, file.as_deref());
    publish(&app, &view);
    view
}

/// 拖动整段休息的进度条；转发给会话状态机。
#[tauri::command(rename = "player-seek")]
pub fn player_seek(
    app: AppHandle,
    seconds: Option<f64>,
    percent: Option<f64>,
    state: State<'_, Mutex<AppState>>,
) -> PlayerView {
    let now = engine::now_ms();
    let effects = {
        let mut guard = state::lock(&state);
        let duration = guard
            .session
            .view(guard.scheduler.is_paused())
            .lock
            .map_or(0, |view| view.duration_sec);
        let target = target_seconds(seconds, percent, duration);
        guard.session.lock_seek(target, now)
    };
    engine::apply_session_effects(&app, effects, now);
    engine::sync_views(&app);
    let view = {
        let guard = state::lock(&state);
        current(&guard)
    };
    publish(&app, &view);
    view
}

/// 拖动当前视频的进度条。
#[tauri::command(rename = "p-seek")]
pub fn p_seek(
    app: AppHandle,
    seconds: Option<f64>,
    percent: Option<f64>,
    state: State<'_, Mutex<AppState>>,
) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        mutate(&guard, |local, base| {
            local.video_elapsed = target_seconds(seconds, percent, base.video_duration);
        })
    };
    publish(&app, &view);
    view
}

/// 开关背景音乐；打开时按当前声源与音量播放，关闭时停止。
#[tauri::command(rename = "player-sound")]
pub fn player_sound(app: AppHandle, state: State<'_, Mutex<AppState>>) -> PlayerView {
    let picked = player_local().noise_id.clone();
    let (view, file) = {
        let guard = state::lock(&state);
        let file = noise_file_of(&guard, picked.as_deref());
        let view = mutate(&guard, |local, _| local.white_noise = !local.white_noise);
        (view, file)
    };
    if view.white_noise {
        let volume = if view.muted { 0 } else { view.volume };
        if let Err(err) = media::start_white_noise(volume, file.as_deref()) {
            eprintln!("[audio] 背景音乐播放失败：{err}");
        }
    } else {
        media::stop_white_noise();
    }
    publish(&app, &view);
    view
}

/// 选择白噪音声源：空 id 表示清除选择并关闭白噪音；非空 id 只记录选择。
///
/// 声源的音频本体由媒体层按开关播放（`player-sound`）；本命令负责让各窗口的
/// 声源高亮一致，不在锁屏未开时抢跑播放。
#[tauri::command(rename = "player-noise-pick")]
pub fn player_noise_pick(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    id: Option<String>,
) -> PlayerView {
    let view = {
        let guard = state::lock(&state);
        mutate(&guard, |local, _| match id.as_deref() {
            None | Some("") => {
                local.noise_id = None;
                local.white_noise = false;
            }
            Some(picked) => local.noise_id = Some(picked.to_string()),
        })
    };
    if !view.white_noise {
        media::stop_white_noise();
    }
    publish(&app, &view);
    view
}

/// 修改今日清单并提交：写回共享域、落盘、广播 `data://changed` 与 `today://changed`。
///
/// # Errors
/// 数据未初始化、JSON 格式不对或提交失败时返回 [`CommandError`]。
fn with_today<R>(
    app: &AppHandle,
    apply: impl FnOnce(&mut Vec<task_shared::TaskItem>) -> Result<R, CommandError>,
) -> Result<R, CommandError> {
    let (result, items) = task_shared::update_domain(app, task_shared::Domain::Today, |value| {
        let raw = value
            .get("items")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([]));
        let mut items = task_shared::parse_items(&raw)?;
        let result = apply(&mut items)?;
        value["items"] = serde_json::to_value(&items).map_err(|err| {
            eprintln!(
                "[player] 序列化锁屏今日任务失败 count={}：{err}",
                items.len()
            );
            CommandError::from(task_shared::invalid_payload(&err.to_string()))
        })?;
        Ok((result, items))
    })?;
    let view = task_shared::today_view(&items, today_cmd::markdown_mode());
    engine::broadcast(app, crate::app::events::TODAY_CHANGED, &view);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 勾选父任务时整棵子树同步完成。
    #[test]
    fn toggle_propagates_to_subtree() {
        let mut items = vec![
            task_shared::TaskItem::new("a".to_string(), "a", 1, false),
            task_shared::TaskItem::new("b".to_string(), "b", 2, false),
            task_shared::TaskItem::new("c".to_string(), "c", 2, false),
        ];
        today_cmd::op_toggle(&mut items, &"a".to_string()).expect("勾选不应失败");
        assert!(items.iter().all(|item| item.done));
    }

    /// 删除父任务时连带子任务，返回被删标题与子任务条数。
    #[test]
    fn remove_counts_descendants() {
        let mut items = vec![
            task_shared::TaskItem::new("a".to_string(), "父任务", 1, false),
            task_shared::TaskItem::new("b".to_string(), "子任务", 2, false),
            task_shared::TaskItem::new("c".to_string(), "另一条", 1, false),
        ];
        let extra = today_cmd::op_remove(&mut items, &"a".to_string()).expect("应能删除");
        assert_eq!(extra, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "c");
    }

    /// 目标秒数支持秒与百分比，百分比到顶即终点。
    #[test]
    fn target_seconds_handles_percent_and_end() {
        assert_eq!(target_seconds(Some(30.0), None, 60), 30);
        assert_eq!(target_seconds(None, Some(50.0), 60), 30);
        assert_eq!(target_seconds(None, Some(99.5), 60), 60);
        assert_eq!(target_seconds(Some(-5.0), None, 60), 0);
    }

    /// 造一份带一段视频的锁屏视图，用于验证进入锁屏时的播放态。
    fn lock_with_video(mode: LockMode) -> LockSessionView {
        LockSessionView {
            preview: false,
            mode,
            kicker: "午间健康锁屏".into(),
            when: "视频 · 00:11".into(),
            title: "起来活动一下".into(),
            body: "跟着视频动一动。".into(),
            img: String::new(),
            bg: String::new(),
            alt: String::new(),
            media_title: "工位肩颈拉伸".into(),
            duration_sec: 1200,
            elapsed_sec: 0,
            playing: true,
            complete: false,
            complete_title: String::new(),
            complete_text: String::new(),
            auto_close_left: 0,
            exit_hint: String::new(),
            exit_button_text: "退出".into(),
            videos: vec![LibraryItem {
                id: "v1".into(),
                kind: crate::domain::model::LibraryKind::Video,
                title: "工位肩颈拉伸".into(),
                cover: String::new(),
                src: "file:///v1.mp4".into(),
                duration: 11,
                tip: String::new(),
                alt: String::new(),
            }],
            video_duration: 11,
            video_has_file: true,
            stage_fullscreen: false,
            exit_method: ExitMethod::Button,
            cue_start: true,
            cue_end: true,
            volume: 60,
            cue_volume: 60,
            noise_enabled: false,
            noise_id: "default".into(),
        }
    }

    /// R08-10：进入锁屏（含预览）时视频默认不播放，等用户点一下再起播。
    #[test]
    fn new_lock_does_not_autoplay_video() {
        let mut local = PlayerLocal::default();
        let lock = lock_with_video(LockMode::Video);
        sync_local(&mut local, Some(&lock), 60, None);
        let view = render(&local, Some(&lock));
        assert!(!view.video_playing, "进入锁屏时不应自动播放视频");
        assert_eq!(view.video_elapsed, 0, "视频应从开头开始");
    }

    /// R08-10：预览模式进入锁屏同样不自动播放。
    #[test]
    fn preview_lock_does_not_autoplay_video() {
        let mut local = PlayerLocal::default();
        let mut lock = lock_with_video(LockMode::Video);
        lock.preview = true;
        sync_local(&mut local, Some(&lock), 60, None);
        let view = render(&local, Some(&lock));
        assert!(!view.video_playing, "预览模式也不应自动播放视频");
    }
}
