//! 共享数据命令：拉快照、首次初始化、带版本号提交。

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app::{engine, events, state};
use crate::app::state::AppState;
use crate::domain::error::DomainError;
use crate::domain::model::{CommandError, SharedData, Snapshot};

/// 广播用的载荷：快照加上提交来源窗口。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataChanged {
    /// 版本号。
    pub revision: u64,
    /// 是否已初始化。
    pub initialized: bool,
    /// 数据本体。
    pub data: Option<SharedData>,
    /// 来源窗口标识，空串表示来自后端。
    pub source: String,
}

/// 拉取最新快照。
#[tauri::command]
pub fn data_pull(state: State<'_, Mutex<AppState>>) -> Snapshot {
    state::lock(&state).store.snapshot()
}

/// 首次写入基准数据；已经初始化过时返回现有快照。
#[tauri::command]
pub fn data_init(
    data: SharedData,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Snapshot {
    let (snapshot, changed) = state::lock(&state).store.init(data);
    if changed {
        let domains = crate::app::store::all_domains();
        if let Err(err) = persist(&app, &domains) {
            eprintln!("[data] 首次落盘失败：{err}");
        }
        engine::after_data_changed(&app, &["settings".to_string(), "reminders".to_string()]);
        notify(&app);
        // 内容库来自内容目录扫描，播种完成后补一次扫描填充清单。
        crate::app::library_scan::spawn(&app);
    }
    snapshot
}

/// 带版本号提交；版本不符时返回 `stale` 与最新快照。
///
/// 提交与落盘在同一把状态锁里完成：写盘失败时把内存快照退回提交前，
/// 因此「返回错误」等价于「共享数据没有变」，不会出现内存与磁盘分叉。
///
/// # Errors
/// 版本号与后端不一致时返回 [`CommandError`]，错误码 `stale`；取不到数据目录
/// 或写盘失败时返回 `storage`。
#[tauri::command]
pub fn data_commit(
    base_revision: u64,
    data: SharedData,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<Snapshot, CommandError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| DomainError::new("storage", format!("取应用数据目录失败：{err}")))?;
    let (snapshot, changed) = {
        let mut guard = state::lock(&state);
        let previous = guard.store.data().cloned();
        let previous_revision = guard.store.snapshot().revision;
        let (snapshot, changed) = guard.store.commit(base_revision, data)?;
        if let Err(err) = guard.store.save_domains(&dir, &changed) {
            guard.store.restore(previous, previous_revision);
            return Err(err.into());
        }
        (snapshot, changed)
    };
    engine::after_data_changed(&app, &changed);
    notify(&app);
    Ok(snapshot)
}

/// 把发生变化的域写到应用数据目录。
///
/// # Errors
/// 取不到数据目录或写入失败时返回 [`DomainError`]，消息里带文件路径。
fn persist(app: &AppHandle, domains: &[String]) -> Result<(), DomainError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| DomainError::new("storage", format!("取应用数据目录失败：{err}")))?;
    let manager = app.state::<Mutex<AppState>>();
    let guard = state::lock(&manager);
    guard.store.save_domains(&dir, domains)
}

/// 广播共享数据变更，供命令层与内容扫描共用。
pub fn notify(app: &AppHandle) {
    let manager = app.state::<Mutex<AppState>>();
    let snapshot = state::lock(&manager).store.snapshot();
    let payload = DataChanged {
        revision: snapshot.revision,
        initialized: snapshot.initialized,
        data: snapshot.data,
        source: String::new(),
    };
    if let Err(err) = app.emit(events::DATA_CHANGED, payload) {
        eprintln!("[data] 广播快照失败：{err}");
    }
}
