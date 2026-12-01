//! 共享数据命令：拉快照、带版本号提交。

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app::state::AppState;
use crate::app::{engine, events, state};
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

/// 带版本号提交；版本不符时返回 `stale` 与最新快照。
///
/// 提交与落盘在同一把状态锁里完成：写盘失败时把内存快照退回提交前，
/// 因此「返回错误」等价于「共享数据没有变」，不会出现内存与磁盘分叉。
///
/// # Errors
/// 版本号与后端不一致时返回 [`CommandError`]，错误码 `stale`；写盘失败时返回 `storage`。
#[tauri::command]
pub fn data_commit(
    base_revision: u64,
    data: SharedData,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<Snapshot, CommandError> {
    let (snapshot, changed) = {
        let mut guard = state::lock(&state);
        let previous = guard.store.data().cloned();
        let previous_revision = guard.store.snapshot().revision;
        let (snapshot, changed) = guard.store.commit(base_revision, data)?;
        if let Err(err) = guard.store.save_domains(&changed) {
            eprintln!(
                "[data] 提交共享数据落盘失败，已回滚内存快照 baseRevision={base_revision} changedDomains={changed:?}：{err}"
            );
            guard.store.restore(previous, previous_revision);
            return Err(err.into());
        }
        (snapshot, changed)
    };
    engine::after_data_changed(&app, &changed);
    notify(&app);
    Ok(snapshot)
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
