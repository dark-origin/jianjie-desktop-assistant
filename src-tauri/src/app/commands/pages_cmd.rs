//! 弹窗提醒里的视频播放窗口命令：打开、关闭、播放控制与最大化。
//!
//! 视频弹窗是一个铺满工作区的独立窗口（`video`），因为浮层需要整屏尺寸；
//! 状态不写共享域，进度由后台每 250 毫秒推进一次。数据来自内容库，标题、封面、
//! 时长都在打开时定下来。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::app::{engine, state, windows};
use crate::domain::model::{LibraryItem, LibraryKind, ToastConfig, ToastItem, ToastKind};

/// 视频弹窗状态变化事件，与前端 `EVENT_NAMES.videoModalChanged` 逐字一致。
pub const VIDEO_CHANGED: &str = "video://changed";

/// 进度推进间隔（毫秒），与原型 250 毫秒一致。
const TICK_MS: u64 = 250;

/// 视频弹窗视图，字段与前端 `VideoModalView` 一致。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoModalView {
    /// 是否打开。
    pub open: bool,
    /// 内容库条目 id。
    pub item_id: String,
    /// 视频标题。
    pub title: String,
    /// 封面图。
    pub cover: String,
    /// 封面替代文本。
    pub alt: String,
    /// 左下角时长角标。
    pub badge: String,
    /// 视频总时长，秒。
    pub duration_sec: u32,
    /// 当前进度，秒。
    pub elapsed_sec: f64,
    /// 是否在播放。
    pub playing: bool,
    /// 是否静音。
    pub muted: bool,
    /// 本次音量，0–100。
    pub volume: u8,
    /// 是否最大化。
    pub maxed: bool,
}

impl VideoModalView {
    /// 关闭态；音量取已生效设置的默认音量。
    fn closed(volume: u8) -> Self {
        Self {
            open: false,
            item_id: String::new(),
            title: String::new(),
            cover: String::new(),
            alt: String::new(),
            badge: String::new(),
            duration_sec: 0,
            elapsed_sec: 0.0,
            playing: false,
            muted: false,
            volume,
            maxed: false,
        }
    }
}

/// 进程内唯一的视频弹窗状态。
static MODAL: LazyLock<Mutex<VideoModalView>> =
    LazyLock::new(|| Mutex::new(VideoModalView::closed(60)));

/// 进度计时器是否在运行，避免每次打开都叠一条后台任务。
static TICKING: AtomicBool = AtomicBool::new(false);

/// 取视频弹窗锁；锁中毒时继续用内部数据。
fn modal() -> std::sync::MutexGuard<'static, VideoModalView> {
    MODAL.lock().unwrap_or_else(|poison| {
        eprintln!("[pages] VideoModalView 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 读取当前弹窗视图。
fn snapshot() -> VideoModalView {
    modal().clone()
}

/// 广播视频弹窗视图。
fn publish(app: &AppHandle, view: &VideoModalView) {
    engine::broadcast(app, VIDEO_CHANGED, view);
}

/// 把秒数格式化成 `mm:ss`。
fn fmt_clock(total_seconds: f64) -> String {
    let seconds = total_seconds.max(0.0).round() as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// 在内容库里按 id 找一条视频。
fn find_video(state: &AppState, id: &str) -> Option<LibraryItem> {
    engine::library_of(state)
        .items
        .into_iter()
        .find(|item| item.id == id && item.kind == LibraryKind::Video)
}

/// 启动进度计时器；已经在运行时直接返回。
fn ensure_ticker(app: &AppHandle) {
    if TICKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(TICK_MS));
        loop {
            ticker.tick().await;
            let view = {
                let mut guard = modal();
                if !guard.open {
                    None
                } else {
                    advance(&mut guard);
                    Some(guard.clone())
                }
            };
            let Some(view) = view else {
                TICKING.store(false, Ordering::SeqCst);
                // 计时器刚停下时窗口可能又打开了一次，补一条新的计时器。
                if modal().open {
                    ensure_ticker(&handle);
                }
                return;
            };
            engine::broadcast(&handle, VIDEO_CHANGED, &view);
        }
    });
}

/// 推进一次进度：播放到结尾时停在终点。
fn advance(view: &mut VideoModalView) {
    if !view.playing || view.duration_sec == 0 {
        return;
    }
    let duration = f64::from(view.duration_sec);
    view.elapsed_sec = (view.elapsed_sec + TICK_MS as f64 / 1000.0).min(duration);
    if view.elapsed_sec >= duration {
        view.playing = false;
    }
}

/// 页面拉取：视频弹窗状态随 `pages.get` 一起下发。
#[tauri::command(rename = "pages.get")]
pub fn pages_get() -> serde_json::Value {
    serde_json::json!({ "video": snapshot() })
}

/// 提示条列表；队列由后端维护。
#[tauri::command(rename = "toast.get")]
pub fn toast_get(state: State<'_, Mutex<AppState>>) -> Vec<ToastItem> {
    crate::app::commands::toast_cmd::toast_list(state)
}

/// 打开视频弹窗；找不到视频时提示并保持原状态。
#[tauri::command(rename = "video-open")]
pub fn video_open(app: AppHandle, id: String, state: State<'_, Mutex<AppState>>) -> VideoModalView {
    let (found, default_volume) = {
        let guard = state::lock(&state);
        (find_video(&guard, &id), engine::config_of(&guard).volume)
    };
    let Some(item) = found else {
        engine::push_toast(
            &app,
            ToastConfig {
                kind: Some(ToastKind::Warn),
                title: "找不到这条视频".into(),
                body: Some("内容库里没有这个视频，可能已经被删除。".into()),
                sticky: None,
                action_label: None,
                action_act: None,
                action_args: None,
            },
        );
        return snapshot();
    };
    let view = {
        let mut guard = modal();
        *guard = VideoModalView {
            open: true,
            item_id: item.id.clone(),
            title: item.title.clone(),
            cover: item.cover.clone(),
            alt: item.alt.clone(),
            badge: format!("视频 · {}", fmt_clock(f64::from(item.duration))),
            duration_sec: item.duration,
            elapsed_sec: 0.0,
            playing: true,
            muted: false,
            volume: default_volume,
            maxed: false,
        };
        guard.clone()
    };
    publish(&app, &view);
    windows::show_video_modal(&app);
    ensure_ticker(&app);
    view
}

/// 关闭视频弹窗并重置为关闭态。
#[tauri::command(rename = "vm-close")]
pub fn vm_close(app: AppHandle, state: State<'_, Mutex<AppState>>) -> VideoModalView {
    let volume = {
        let guard = state::lock(&state);
        engine::config_of(&guard).volume
    };
    let view = {
        let mut guard = modal();
        if !guard.open {
            return guard.clone();
        }
        *guard = VideoModalView::closed(volume);
        guard.clone()
    };
    publish(&app, &view);
    windows::hide_video_modal(&app);
    view
}

/// 播放或暂停；带 `percent` 时按百分比跳转。
#[tauri::command(rename = "vm-toggle")]
pub fn vm_toggle(app: AppHandle, percent: Option<f64>) -> VideoModalView {
    let view = {
        let mut guard = modal();
        if !guard.open {
            return guard.clone();
        }
        if let Some(percent) = percent.filter(|value| value.is_finite()) {
            let duration = f64::from(guard.duration_sec);
            let elapsed = (duration * percent / 100.0).clamp(0.0, duration);
            guard.elapsed_sec = elapsed;
            guard.playing = elapsed < duration;
        } else {
            guard.playing = !guard.playing;
            if guard.playing && guard.elapsed_sec >= f64::from(guard.duration_sec) {
                guard.elapsed_sec = 0.0;
            }
        }
        guard.clone()
    };
    publish(&app, &view);
    view
}

/// 开关静音；带 `volume` 时按该音量写入并自动解除或进入静音。
#[tauri::command(rename = "vm-mute")]
pub fn vm_mute(
    app: AppHandle,
    volume: Option<f64>,
    state: State<'_, Mutex<AppState>>,
) -> VideoModalView {
    let fallback = {
        let guard = state::lock(&state);
        engine::config_of(&guard).volume
    };
    let view = {
        let mut guard = modal();
        if !guard.open {
            return guard.clone();
        }
        if let Some(value) = volume.filter(|value| value.is_finite()) {
            let volume = value.clamp(0.0, 100.0).round() as u8;
            guard.volume = volume;
            guard.muted = volume == 0;
        } else if guard.muted {
            guard.volume = if guard.volume == 0 {
                fallback
            } else {
                guard.volume
            };
            guard.muted = false;
        } else {
            guard.muted = true;
        }
        guard.clone()
    };
    publish(&app, &view);
    view
}

/// 在普通大小与近全屏之间切换。
#[tauri::command(rename = "vm-max")]
pub fn vm_max(app: AppHandle) -> VideoModalView {
    let view = {
        let mut guard = modal();
        if !guard.open {
            return guard.clone();
        }
        guard.maxed = !guard.maxed;
        guard.clone()
    };
    publish(&app, &view);
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 进度按 250 毫秒推进，播放到终点后停住。
    #[test]
    fn advance_stops_at_duration() {
        let mut view = VideoModalView::closed(60);
        view.open = true;
        view.duration_sec = 1;
        view.playing = true;
        for _ in 0..6 {
            advance(&mut view);
        }
        assert_eq!(view.elapsed_sec, 1.0);
        assert!(!view.playing);
    }

    /// 暂停时进度不动。
    #[test]
    fn advance_skips_when_paused() {
        let mut view = VideoModalView::closed(60);
        view.open = true;
        view.duration_sec = 10;
        view.playing = false;
        advance(&mut view);
        assert_eq!(view.elapsed_sec, 0.0);
    }

    /// 时长角标按 `mm:ss` 输出。
    #[test]
    fn badge_format_matches_mock() {
        assert_eq!(fmt_clock(11.0), "00:11");
        assert_eq!(fmt_clock(125.0), "02:05");
    }
}
