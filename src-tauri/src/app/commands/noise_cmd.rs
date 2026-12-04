//! 白噪音命令：读取、导入、删除与设置默认声源。
//!
//! 规则全在 [`crate::domain::noise`]，这里只做选文件、复制、落盘与广播。
//! 写命令的顺序固定为「克隆现库 → 规则计算 → 复制文件 → 落盘 → 提交内存」，
//! 失败时内存与磁盘都保持原样，避免界面显示一份没落盘的库。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};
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

/// 导入若干本地音频文件；用户取消或多选时全部入库。
///
/// 文件对话框在阻塞线程池里弹出，不跨 `await` 持状态锁；选到文件后逐个
/// 复制、校验都在同一把状态锁内完成，并发导入不会算出同一个 id互相覆盖音频文件。
/// 部分文件失败时跳过并写日志，成功的照常入库；整批结束统一落盘。
///
/// # Errors
///
/// 打开文件对话框失败或落盘失败时返回对应错误。
#[tauri::command]
pub async fn noise_import(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<NoiseLibrary, CommandError> {
    let pick_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || pick_audio(&pick_app))
        .await
        .map_err(|err| noise::command_error("io", format!("打开文件对话框失败：{err}")))?;
    let sources = picked;
    if sources.is_empty() {
        return Ok(state::lock(&state).noise.clone());
    }
    let mut skipped = 0usize;
    let lib = {
        let mut guard = state::lock(&state);
        let mut next = guard.noise.clone();
        for source in &sources {
            match import_one(&app, &mut next, source) {
                Ok(()) => {}
                Err(err) => {
                    eprintln!(
                        "[noise] 导入音频跳过 source={} code={} message={}",
                        source.display(),
                        err.code,
                        err.message
                    );
                    skipped += 1;
                }
            }
        }
        noise_store::save(&app, &next)?;
        guard.noise = next.clone();
        next
    };
    if skipped > 0 {
        eprintln!(
            "[noise] 本次导入 {} 个成功，{} 个被跳过",
            sources.len() - skipped,
            skipped
        );
    }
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

/// 刷新音频目录：重新读取声源目录下的全部文件并重建库索引。
///
/// 以目录内实际文件为准重算条目清单，落盘后广播变更；纯 IO 不含规则。
/// 扫描在后台线程执行，结束后由 `noise://changed` 事件驱动界面刷新。
#[tauri::command]
pub fn noise_rescan(app: AppHandle) {
    eprintln!("[noise] 手动触发音频目录重扫");
    let scan_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let dir = noise_store::audio_dir(&scan_app);
        if let Err(err) = fs::create_dir_all(&dir) {
            eprintln!("[noise] 创建音频目录失败 dir={}：{err}", dir.display());
            return;
        }
        let lib = noise_store::load(&scan_app);
        let mut next = NoiseLibrary::default();
        let mut skipped = 0usize;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                eprintln!("[noise] 读取音频目录失败 dir={}：{err}", dir.display());
                return;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = extension_of(&path);
            if !noise::ALLOWED_EXT.contains(&ext.as_str()) {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let file_name = match file_name_of(&path) {
                Ok(name) => name,
                Err(err) => {
                    eprintln!("[noise] 重扫跳过 {}：{}", path.display(), err.message);
                    skipped += 1;
                    continue;
                }
            };
            let mut item = match noise::import_item(
                &next,
                &file_name,
                String::new(),
                size,
                crate::app::media_meta::probe_media(&path).duration_secs,
            ) {
                Ok(item) => item,
                Err(err) => {
                    eprintln!("[noise] 重扫跳过 {}：{}", path.display(), err.message);
                    skipped += 1;
                    continue;
                }
            };
            item.src = path.to_string_lossy().into_owned();
            next.items.push(item);
        }
        // 重扫保留现有默认声源（仍在库中时），其余条目以目录为准。
        let default_id = lib.default_id.clone();
        if !default_id.is_empty() {
            let kept = next.items.iter().any(|item| item.id == default_id);
            if kept {
                next.default_id = default_id;
            }
        }
        if skipped > 0 {
            eprintln!("[noise] 重扫完成，{} 个文件被跳过", skipped);
        }
        if let Err(err) = noise_store::save(&scan_app, &next) {
            eprintln!("[noise] 重扫落盘失败：{}", err.message);
            return;
        }
        if let Some(manager) = scan_app.try_state::<std::sync::Mutex<AppState>>() {
            state::lock(&manager).noise = next.clone();
        }
        engine::broadcast(&scan_app, events::NOISE_CHANGED, &next);
        engine::sync_views(&scan_app);
    });
}

/// 在系统文件管理器里打开音频数据目录。
///
/// 目录不存在时先创建；打开动作在后台线程执行，避免堵死命令队列。
#[tauri::command]
pub fn noise_open_dir(app: AppHandle) -> Result<(), CommandError> {
    let dir = noise_store::audio_dir(&app);
    fs::create_dir_all(&dir)
        .map_err(|err| io_error("创建音频目录失败", &err))?;
    let open_app = app.clone();
    let open_dir = dir.to_string_lossy().into_owned();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_opener::OpenerExt;
        if let Err(err) = open_app.opener().open_path(&open_dir, None::<&str>) {
            eprintln!("[noise] 打开音频目录失败 {open_dir}：{err}");
        } else {
            eprintln!("[noise] 已打开音频目录 {open_dir}");
        }
    });
    Ok(())
}

/// 弹系统文件对话框多选音频文件；取消时返回空清单。
///
/// 会阻塞当前线程，必须由 [`tauri::async_runtime::spawn_blocking`] 调用。
fn pick_audio(app: &AppHandle) -> Vec<PathBuf> {
    app.dialog()
        .file()
        .add_filter("音频文件", &noise::ALLOWED_EXT)
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|path| path.into_path().ok())
        .collect()
}

/// 把一个音频文件校验、复制并追加进库；落盘由调用方在整批结束后统一执行。
///
/// 复制失败时删除已经写下的目标文件，保证不留下没有库引用的音频。
fn import_one(app: &AppHandle, lib: &mut NoiseLibrary, source: &Path) -> Result<(), CommandError> {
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
    let mut item = noise::import_item(lib, &file_name, String::new(), size, 0)?;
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
    // 文件已在数据目录内，统一走媒体元数据缓存探测时长。
    item.duration = crate::app::media_meta::probe_media(&target).duration_secs;
    lib.items.push(item);
    Ok(())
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
