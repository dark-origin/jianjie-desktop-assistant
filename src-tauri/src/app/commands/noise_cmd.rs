//! 白噪音命令：读取、导入、删除与设置默认声源。
//!
//! 规则全在 [`crate::domain::noise`]，这里只做选文件、复制、落盘与广播。
//! 写命令的顺序固定为「克隆现库 → 规则计算 → 复制文件 → 落盘 → 提交内存」，
//! 失败时内存与磁盘都保持原样，避免界面显示一份没落盘的库。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::app::state::{self, AppState};
use crate::app::{engine, events, noise_store};
use crate::domain::model::{CommandError, NoiseLibrary};
use crate::domain::noise;

/// 读取白噪音库。
#[tauri::command]
pub fn noise_get(state: State<'_, Mutex<AppState>>) -> NoiseLibrary {
    state::lock(&state).noise.clone()
}

/// 导入一个本地音频文件；用户取消时返回现状。
///
/// 文件对话框在阻塞线程池里弹出，不跨 `await` 持状态锁；选到文件后整段
/// 复制、落盘与内存提交都在同一把状态锁内完成，并发导入不会算出同一个 id
/// 互相覆盖音频文件。
///
/// # Errors
///
/// 扩展名不合法、超过 20MB、读取元数据、复制文件或落盘失败时返回对应错误。
#[tauri::command]
pub async fn noise_import(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<NoiseLibrary, CommandError> {
    let pick_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || pick_audio(&pick_app))
        .await
        .map_err(|err| noise::command_error("io", format!("打开文件对话框失败：{err}")))?;
    let Some(source) = picked else {
        return Ok(state::lock(&state).noise.clone());
    };
    let lib = import_file(&app, &state, &source)?;
    engine::broadcast(&app, events::NOISE_CHANGED, &lib);
    engine::sync_views(&app);
    Ok(lib)
}

/// 删除一条导入声源。
///
/// 先落盘再改内存，落盘失败时列表与物理文件都不动；成功后物理文件在锁外删除。
///
/// # Errors
///
/// 内置声源返回 `builtin`，条目不存在返回 `not-found`，落盘失败返回 `io`。
#[tauri::command]
pub fn noise_delete(
    app: AppHandle,
    id: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<NoiseLibrary, CommandError> {
    let (lib, removed) = {
        let mut guard = state::lock(&state);
        let mut next = guard.noise.clone();
        let removed = noise::delete(&mut next, &id)?;
        noise_store::save(&app, &next)?;
        guard.noise = next.clone();
        (next, removed)
    };
    remove_file(removed.as_deref());
    engine::broadcast(&app, events::NOISE_CHANGED, &lib);
    engine::sync_views(&app);
    Ok(lib)
}

/// 设置默认声源。
///
/// # Errors
///
/// 条目不存在返回 `not-found`，落盘失败返回 `io`。
#[tauri::command]
pub fn noise_default(
    app: AppHandle,
    id: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<NoiseLibrary, CommandError> {
    let lib = {
        let mut guard = state::lock(&state);
        let mut next = guard.noise.clone();
        noise::set_default(&mut next, &id)?;
        noise_store::save(&app, &next)?;
        guard.noise = next.clone();
        next
    };
    engine::broadcast(&app, events::NOISE_CHANGED, &lib);
    engine::sync_views(&app);
    Ok(lib)
}

/// 弹系统文件对话框选一个音频文件；取消时返回 `None`。
///
/// 会阻塞当前线程，必须由 [`tauri::async_runtime::spawn_blocking`] 调用。
fn pick_audio(app: &AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter("音频文件", &noise::ALLOWED_EXT)
        .blocking_pick_file()?
        .into_path()
        .ok()
}

/// 在状态锁内校验、复制并落盘选中的文件，成功后才提交新库。
///
/// 复制或落盘失败时删除已经写下的目标文件，保证不留下没有库引用的音频。
fn import_file(
    app: &AppHandle,
    state: &State<'_, Mutex<AppState>>,
    source: &Path,
) -> Result<NoiseLibrary, CommandError> {
    let file_name = file_name_of(source)?;
    let size = fs::metadata(source)
        .map_err(|err| {
            eprintln!(
                "[noise] 读取导入音频元数据失败 source={}：{err}",
                source.display()
            );
            io_error("读取音频文件失败", &err)
        })?
        .len();
    let mut guard = state::lock(state);
    let mut next = guard.noise.clone();
    let mut item = noise::import_item(&next, &file_name, String::new(), size)?;
    let target = noise_store::audio_dir(app).join(format!("{}.{}", item.id, extension_of(source)));
    if let Err(err) = fs::copy(source, &target) {
        eprintln!(
            "[noise] 复制导入音频失败 source={} target={}：{err}",
            source.display(),
            target.display()
        );
        if let Err(cleanup_err) = fs::remove_file(&target)
            && cleanup_err.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!(
                "[noise] 清理失败的导入音频失败 target={}：{cleanup_err}",
                target.display()
            );
        }
        return Err(io_error("复制音频文件失败", &err));
    }
    item.src = target.to_string_lossy().into_owned();
    next.items.push(item);
    if let Err(err) = noise_store::save(app, &next) {
        eprintln!(
            "[noise] 保存音频库失败，回滚导入文件 target={} code={} message={}",
            target.display(),
            err.code,
            err.message
        );
        if let Err(cleanup_err) = fs::remove_file(&target) {
            eprintln!(
                "[noise] 清理未入库音频失败 target={}：{cleanup_err}",
                target.display()
            );
        }
        return Err(err);
    }
    guard.noise = next.clone();
    Ok(next)
}

/// 取文件名字符串；非 UTF-8 文件名视为读取失败。
fn file_name_of(path: &Path) -> Result<String, CommandError> {
    path.file_name()
        .and_then(|value| value.to_str())
        .map(str::to_string)
        .ok_or_else(|| noise::command_error("file-name", "无法读取音频文件名。"))
}

/// 取小写扩展名，用于拼音频文件名。
fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// 删除物理音频文件；文件已不存在时静默忽略。
fn remove_file(src: Option<&str>) {
    let Some(src) = src.filter(|value| !value.is_empty()) else {
        return;
    };
    if let Err(err) = fs::remove_file(src)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("[noise] 删除音频文件失败 {src}：{err}");
    }
}

/// 把 IO 错误转成命令错误。
fn io_error(message: &str, err: &std::io::Error) -> CommandError {
    noise::command_error("io", format!("{message}：{err}"))
}
