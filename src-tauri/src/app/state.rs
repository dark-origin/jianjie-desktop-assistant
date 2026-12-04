//! 后端进程内的运行时状态：共享数据仓库、调度机、会话与提示条队列。
//!
//! 全部字段放在一把互斥锁后面，命令与每秒心跳都只经这里读写状态，避免多窗口并发
//! 改同一份数据。这里不写业务规则，规则在 `domain`。

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use crate::app::store::SharedStore;
use crate::domain::model::{
    AppConfig, NoiseLibrary, SchedulerView, SessionView, ToastConfig, ToastItem, ToastKind,
};
use crate::domain::scheduler::Scheduler;
use crate::domain::session::Session;

/// 普通提示条的驻留毫秒数。
pub const TOAST_MS: i64 = 5_200;

/// 常驻提示条的驻留毫秒数。
pub const TOAST_STICKY_MS: i64 = 9_000;

/// 卡片窗口没有上报尺寸时的兜底大小。
pub const CARD_FALLBACK: (f64, f64) = (372.0, 420.0);

/// 提示条窗口没有上报尺寸时的兜底大小。
pub const TOAST_FALLBACK: (f64, f64) = (372.0, 120.0);

/// 提示条队列：入队、按 id 移除、按时间到期。
#[derive(Debug, Default)]
pub struct ToastQueue {
    /// 当前列表，按入队顺序。
    items: Vec<ToastItem>,
    /// 每条提示条的到期时间戳。
    expires: BTreeMap<String, i64>,
    /// 自增序号，避免同一毫秒内 id 重复。
    seq: u64,
}

impl ToastQueue {
    /// 推一条提示条，返回生成的那条。
    pub fn push(&mut self, cfg: ToastConfig, now: i64) -> ToastItem {
        self.seq += 1;
        let item = ToastItem {
            id: format!("toast-{now}-{}", self.seq),
            kind: cfg.kind.unwrap_or(ToastKind::Ok),
            title: cfg.title,
            body: cfg.body.unwrap_or_default(),
            sticky: cfg.sticky.unwrap_or(false),
            action_label: cfg.action_label,
            action_act: cfg.action_act,
            action_args: cfg.action_args,
        };
        let delay = if item.sticky {
            TOAST_STICKY_MS
        } else {
            TOAST_MS
        };
        self.expires.insert(item.id.clone(), now + delay);
        self.items.push(item.clone());
        item
    }

    /// 当前列表的拷贝。
    pub fn list(&self) -> Vec<ToastItem> {
        self.items.clone()
    }

    /// 队列是否为空，供心跳判断要不要收起提示条窗口。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 按 id 移除。
    ///
    /// # Returns
    /// 确实移掉了这一条时为 `true`。
    pub fn dismiss(&mut self, id: &str) -> bool {
        let Some(index) = self.items.iter().position(|item| item.id == id) else {
            return false;
        };
        self.items.remove(index);
        self.expires.remove(id);
        true
    }

    /// 清掉到期的提示条。
    ///
    /// # Returns
    /// 是否删掉了至少一条。
    pub fn expire(&mut self, now: i64) -> bool {
        let expired: Vec<String> = self
            .expires
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &expired {
            self.dismiss(id);
        }
        !expired.is_empty()
    }

    /// 清空队列，用于退出与重启。
    pub fn clear(&mut self) {
        self.items.clear();
        self.expires.clear();
    }
}

/// 进程内全部可变状态。
#[derive(Debug)]
pub struct AppState {
    /// 六个共享域与版本号。
    pub store: SharedStore,
    /// 调度机。
    pub scheduler: Scheduler,
    /// 当前会话。
    pub session: Session,
    /// 白噪音库，由 `noise.yml` 落盘。
    pub noise: NoiseLibrary,
    /// 提示条队列。
    pub toasts: ToastQueue,
    /// 上一次见过的已生效设置，用于识别热键与开机自启的变化。
    pub config_cache: Option<AppConfig>,
    /// 卡片窗口上报的尺寸。
    pub card_size: Option<(f64, f64)>,
    /// 提示条窗口上报的尺寸。
    pub toast_size: Option<(f64, f64)>,
    /// 上一次广播的会话视图，用来判断是否需要再发。
    pub last_session: SessionView,
    /// 上一次广播的调度视图。
    pub last_scheduler: SchedulerView,
    /// 上一次渲染的托盘视觉，避免每秒无条件重算像素与重建菜单。
    pub last_tray: Option<crate::app::tray::TrayVisual>,
    /// 当前弹窗背景音乐签名；`None` 表示没有弹窗音频在播。
    pub popup_audio: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            store: SharedStore::default(),
            scheduler: Scheduler::default(),
            session: Session::default(),
            noise: NoiseLibrary::default(),
            toasts: ToastQueue::default(),
            config_cache: None,
            card_size: None,
            toast_size: None,
            last_session: SessionView::default(),
            last_scheduler: SchedulerView {
                paused: false,
                pause_reason: None,
                pause_status_text: "运行中".into(),
                menu_pause_text: "运行中".into(),
                next_fire_at: std::collections::BTreeMap::new(),
            },
            last_tray: None,
            popup_audio: None,
        }
    }
}

/// 取状态锁；锁中毒时继续用内部数据，避免一处 panic 让整个应用失去响应。
pub fn lock<'a>(state: &'a tauri::State<'_, Mutex<AppState>>) -> MutexGuard<'a, AppState> {
    state.lock().unwrap_or_else(|poison| {
        eprintln!("[state] AppState 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}
