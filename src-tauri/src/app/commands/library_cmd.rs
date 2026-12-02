//! 内容库命令：页签视图、搜索与选中、演示导入、绑定、删除与标题编辑。
//!
//! 内容库与默认锁屏视频属于共享数据，绑定与删除会立即提交并同步三份设置副本；
//! 搜索词与选中项是纯界面状态，存在 [`crate::app::commands::ui::UiState`]。

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use tauri_plugin_dialog::DialogExt;

use crate::app::commands::ui::{self, LibraryResultView, UiState};
use crate::app::state::{self, AppState};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::library as lib_rules;
use crate::domain::model::{
    CommandError, LibraryKind, PreviewRequest, Reminder, SessionKind, ToastKind,
};
use crate::domain::pick::RANDOM_CONTENT;
use crate::domain::settings;

/// 导入提示条的三个文案。
pub struct ImportPrompt {
    /// 提示条标题。
    pub title: &'static str,
    /// 提示条正文。
    pub body: &'static str,
    /// 操作按钮文案。
    pub action_label: &'static str,
}

/// 内容库的纯规则，命令包装与集成测试共用。
pub mod rules {
    use super::*;

    /// 指定页签的视图。
    pub fn view(state: &AppState, ui: &mut UiState, kind: LibraryKind) -> LibraryResultView {
        ui::library_view(state, ui, kind)
    }

    /// 更新搜索词；`reset` 为真时清空选中项。
    pub fn search(
        state: &AppState,
        ui: &mut UiState,
        kind: LibraryKind,
        query: &str,
        reset: bool,
    ) -> LibraryResultView {
        *ui::query_of_mut(ui, kind) = query.to_string();
        if reset {
            *ui::selection_of_mut(ui, kind) = String::new();
        }
        ui::library_view(state, ui, kind)
    }

    /// 选中一条内容；找不到时回落到给定页签。
    pub fn select(
        state: &AppState,
        ui: &mut UiState,
        id: &str,
        fallback: LibraryKind,
    ) -> LibraryResultView {
        let lib = ui::library(state);
        let found = lib_rules::find(&lib, id).map(|item| (item.kind, item.id.clone()));
        match found {
            Some((kind, id)) => {
                *ui::selection_of_mut(ui, kind) = id;
                ui::library_view(state, ui, kind)
            }
            None => ui::library_view(state, ui, fallback),
        }
    }

    /// 按页签的导入文件过滤器；扩展名与内容扫描保持一致。
    ///
    /// # Errors
    /// 不认识的页签返回 `bad-kind`。
    pub fn import_filter(kind: LibraryKind) -> (&'static str, Vec<&'static str>) {
        match kind {
            LibraryKind::Video => ("视频文件", vec!["mp4", "webm"]),
            LibraryKind::Image => ("图片文件", vec!["jpg", "jpeg", "png"]),
        }
    }

    /// 把一条视频设为默认锁屏视频，并同步三份设置副本。
    ///
    /// # Errors
    /// 内容不存在返回 `library-not-found`；不是视频返回 `not-a-video`。
    pub fn bind(
        state: &mut AppState,
        ui: &mut UiState,
        id: &str,
    ) -> Result<(LibraryResultView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let mut lib = ui::library(state);
        lib_rules::bind_video(&mut lib, id)?;
        let mut draft = ui::config_draft(ui).clone();
        let changed = ui::update_store(state, |data| {
            data.library = lib;
            settings::sync_video_id(
                &mut data.config_saved,
                &mut draft,
                &mut data.config_applied,
                id,
            );
        })?;
        *ui::config_draft(ui) = draft;
        Ok((ui::library_view(state, ui, LibraryKind::Video), changed))
    }

    /// 删除一条内容，处理默认视频改绑与提醒内容回落。
    ///
    /// # Errors
    /// 内容不存在返回 `library-not-found`。
    pub fn delete(
        state: &mut AppState,
        ui: &mut UiState,
        id: &str,
    ) -> Result<(LibraryResultView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let mut lib = ui::library(state);
        let mut reminders = ui::reminders_draft(ui).clone();
        let outcome = lib_rules::delete(&mut lib, &mut reminders, id)?;
        *ui::reminders_draft(ui) = reminders;
        let mut saved = ui::reminders_saved(state);
        reset_content_refs(&mut saved, id, outcome.kind);
        let kind = outcome.kind;
        let removed_default = outcome.removed_default_video;
        let new_default = outcome.new_default_video.clone().unwrap_or_default();
        let mut draft = ui::config_draft(ui).clone();
        let changed = ui::update_store(state, |data| {
            data.library = lib;
            data.reminders_saved = saved;
            if removed_default {
                settings::sync_video_id(
                    &mut data.config_saved,
                    &mut draft,
                    &mut data.config_applied,
                    &new_default,
                );
            }
        })?;
        *ui::config_draft(ui) = draft;
        Ok((ui::library_view(state, ui, kind), changed))
    }

    /// 改写内容标题；标题为空时返回 `true` 表示保留原值。
    ///
    /// # Errors
    /// 内容不存在返回 `library-not-found`；字段不是标题返回 `unsupported-field`。
    pub fn field(
        state: &mut AppState,
        ui: &mut UiState,
        id: &str,
        field: &str,
        value: &str,
    ) -> Result<(LibraryResultView, bool, Vec<String>), CommandError> {
        if field != "title" {
            return Err(DomainError::new("unsupported-field", "不支持的内容字段").into());
        }
        let kind = {
            let lib = ui::library(state);
            lib_rules::find(&lib, id)
                .map(|item| item.kind)
                .unwrap_or(LibraryKind::Video)
        };
        if value.trim().is_empty() {
            return Ok((ui::library_view(state, ui, kind), true, Vec::new()));
        }
        let mut lib = ui::library(state);
        lib_rules::update_title(&mut lib, id, value)?;
        let changed = ui::update_store(state, |data| data.library = lib)?;
        Ok((ui::library_view(state, ui, kind), false, changed))
    }

    /// 重命名内容：校验新名后更新标题与条目 id，并给出新旧文件路径供命令层改名。
    ///
    /// 名字取文件主名（去扩展名）；不合法字符替换成下划线。条目 id 与标题
    /// 一起改，保证「标题 = 文件名」的约定在重扫后依然成立。
    ///
    /// # Errors
    /// 内容不存在返回 `library-not-found`；新名为空返回 `title-empty`。
    #[allow(clippy::type_complexity)]
    pub fn rename(
        state: &mut AppState,
        ui: &mut UiState,
        id: &str,
        value: &str,
        old_path: Option<PathBuf>,
    ) -> Result<
        (
            LibraryResultView,
            Vec<String>,
            Option<PathBuf>,
            Option<PathBuf>,
        ),
        CommandError,
    > {
        let name = sanitize_name(value);
        if name.is_empty() {
            return Err(DomainError::new("title-empty", "名称不能为空").into());
        }
        let (new_path, kind) = {
            let lib = ui::library(state);
            let item = lib_rules::find(&lib, id)
                .ok_or_else(|| DomainError::new("library-not-found", "内容不存在或已被删除"))?;
            let ext = old_path
                .as_ref()
                .and_then(|path| path.extension().map(|ext| ext.to_os_string()))
                .unwrap_or_default();
            let new_path = old_path
                .as_ref()
                .map(|path| path.with_file_name(format!("{name}.{}", ext.to_string_lossy())));
            (new_path, item.kind)
        };
        let mut lib = ui::library(state);
        let new_id = name.clone();
        lib_rules::rename_entry(&mut lib, id, &new_id, &name)?;
        let changed = ui::update_store(state, |data| data.library = lib)?;
        *ui::query_of_mut(ui, kind) = String::new();
        Ok((
            ui::library_view(state, ui, kind),
            changed,
            old_path,
            new_path,
        ))
    }

    /// 组装内容预览请求。
    pub fn preview_request(state: &AppState, id: &str) -> Option<(LibraryKind, PreviewRequest)> {
        let lib = ui::library(state);
        let item = lib_rules::find(&lib, id)?;
        Some((
            item.kind,
            PreviewRequest {
                kind: SessionKind::Lock,
                form: None,
                reminder: None,
                reminder_id: None,
                item_id: Some(id.to_string()),
            },
        ))
    }

    /// 内容类型对应的命令入参文本。
    pub fn kind_text(kind: LibraryKind) -> &'static str {
        match kind {
            LibraryKind::Video => "video",
            LibraryKind::Image => "image",
        }
    }

    /// 清洗文件名：去首尾空白，替换 Windows 非法字符；结果可能为空。
    fn sanitize_name(value: &str) -> String {
        const ILLEGAL: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
        value
            .trim()
            .chars()
            .map(|ch| if ILLEGAL.contains(&ch) { '_' } else { ch })
            .collect::<String>()
    }

    /// 把一批提醒里指向被删内容的选择回落到随机轮换，需求 R04-11。
    fn reset_content_refs(list: &mut [Reminder], id: &str, kind: LibraryKind) {
        for reminder in list {
            match kind {
                LibraryKind::Video if reminder.content_video == id => {
                    reminder.show_video = true;
                    reminder.content_video = RANDOM_CONTENT.to_string();
                }
                LibraryKind::Image if reminder.content_bg == id => {
                    reminder.content_bg = RANDOM_CONTENT.to_string();
                }
                _ => {}
            }
        }
    }
}

/// 广播内容库视图。
pub fn publish(app: &AppHandle, kind: LibraryKind) {
    let manager = app.state::<Mutex<AppState>>();
    let view = {
        let guard = state::lock(&manager);
        let mut ui = ui::lock_ui();
        ui::library_view(&guard, &mut ui, kind)
    };
    engine::broadcast(app, events::LIBRARY_CHANGED, &view);
}

/// 读取内容库视图。
#[tauri::command]
pub fn library_get(kind: Option<String>, state: State<'_, Mutex<AppState>>) -> LibraryResultView {
    let kind = ui::kind_arg(kind.as_deref());
    let guard = state::lock(&state);
    let mut ui = ui::lock_ui();
    rules::view(&guard, &mut ui, kind)
}

/// 搜索当前页签的内容。
#[tauri::command]
pub fn lib_search(
    kind: Option<String>,
    query: Option<String>,
    reset: Option<bool>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let kind = ui::kind_arg(kind.as_deref());
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::search(
            &guard,
            &mut ui,
            kind,
            query.as_deref().unwrap_or_default(),
            reset.unwrap_or(false),
        )
    };
    publish(&app, kind);
    Ok(view)
}

/// 选中一张卡片。
#[tauri::command]
pub fn lib_select(
    id: String,
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let fallback = ui::kind_arg(kind.as_deref());
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::select(&guard, &mut ui, &id, fallback)
    };
    let kind = view.kind;
    publish(&app, kind);
    Ok(view)
}

/// 弹系统文件对话框多选导入；真实复制进内容目录后触发重扫。
///
/// 复制完成的清单由 [`crate::app::library_scan`] 后台扫描回填，广播
/// `data://changed` 与 `library://changed` 后各窗口自动刷新。取消选择时
/// 返回现状。
///
/// # Errors
///
/// 打开文件对话框失败或创建内容目录失败时返回对应错误。
#[tauri::command]
pub async fn lib_import(
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let kind = ui::kind_arg(kind.as_deref());
    let pick_app = app.clone();
    let (_filter, sources) = tauri::async_runtime::spawn_blocking(move || {
        let filter = rules::import_filter(kind);
        let picked = pick_files(&pick_app, filter.clone());
        (filter, picked)
    })
    .await
    .map_err(|err| DomainError::new("io", format!("打开文件对话框失败：{err}")))?;
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::view(&guard, &mut ui, kind)
    };
    if sources.is_empty() {
        return Ok(view);
    }
    let dir = crate::app::library_scan::content_dir(&app, kind);
    std::fs::create_dir_all(&dir)
        .map_err(|err| DomainError::new("io", format!("创建内容目录失败：{err}")))?;
    let mut copied = 0usize;
    let mut skipped = 0usize;
    for source in &sources {
        match copy_into(&dir, source) {
            Ok(()) => copied += 1,
            Err(message) => {
                eprintln!("[library] 导入跳过 {}：{message}", source.display());
                skipped += 1;
            }
        }
    }
    eprintln!(
        "[library] 导入完成 copied={copied} skipped={skipped} total={}",
        sources.len()
    );
    // 内容库由扫描式填充：复制完成后重扫一次，条目、时长与封面随之更新。
    crate::app::library_scan::spawn(&app);
    let (title, body) = if skipped == 0 {
        (
            format!("已导入 {copied} 个文件"),
            format!("内容目录：{}", dir.display()),
        )
    } else {
        (
            format!("已导入 {copied} 个，跳过 {skipped} 个"),
            "不支持的扩展名或复制失败，详见运行日志".to_string(),
        )
    };
    ui::toast(&app, ToastKind::Ok, &title, &body);
    Ok(view)
}

/// 弹系统文件对话框多选文件；取消时返回空清单。
///
/// 会阻塞当前线程，必须由 [`tauri::async_runtime::spawn_blocking`] 调用。
fn pick_files(app: &AppHandle, filter: (&str, Vec<&str>)) -> Vec<PathBuf> {
    app.dialog()
        .file()
        .set_title(filter.0)
        .add_filter(filter.0, &filter.1)
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|path| path.into_path().ok())
        .collect()
}

/// 把一个文件复制进内容目录；扩展名不合法或同名冲突时返回错误消息。
fn copy_into(dir: &std::path::Path, source: &std::path::Path) -> Result<(), String> {
    let Some(name) = source.file_name().map(|name| name.to_os_string()) else {
        return Err("无法读取文件名".into());
    };
    let ext = source
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    const IMPORT_EXTS: [&str; 5] = ["mp4", "webm", "jpg", "jpeg", "png"];
    if !IMPORT_EXTS.contains(&ext.as_str()) {
        return Err(format!("不支持的扩展名：{ext}"));
    }
    let target = dir.join(name);
    if target.exists() {
        return Err("内容目录里已有同名文件".into());
    }
    std::fs::copy(source, &target).map_err(|err| format!("复制失败：{err}"))?;
    Ok(())
}

/// 重命名内容：同时更新内存标题与物理文件名。
#[tauri::command]
pub fn lib_rename(
    id: String,
    value: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let old_path = crate::app::library_scan::find_entry_file(&app, &id);
    let outcome = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::rename(&mut guard, &mut ui, &id, &value, old_path)
    };
    let (view, changed, old_path, new_path) = match outcome {
        Ok(result) => result,
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "重命名失败", err.message.clone());
            publish(&app, LibraryKind::Video);
            return Err(err);
        }
    };
    ui::finish(&app, &changed)?;
    if let (Some(old_path), Some(new_path)) = (old_path, new_path) {
        if let Err(err) = std::fs::rename(&old_path, &new_path) {
            eprintln!(
                "[library] 重命名文件失败 {} → {}：{err}",
                old_path.display(),
                new_path.display()
            );
            ui::toast(
                &app,
                ToastKind::Warn,
                "标题已更新，重命名文件失败",
                err.to_string(),
            );
        } else {
            // 文件名变了，条目 id 跟着变；重扫后清单与封面缓存重新对齐。
            crate::app::library_scan::spawn(&app);
        }
    }
    publish(&app, view.kind);
    Ok(view)
}

/// 触发一次内容目录重扫：读取目录下所有文件，符合规范的重新入列表。
#[tauri::command]
pub fn lib_rescan(app: AppHandle) {
    eprintln!("[library] 手动触发内容目录重扫");
    crate::app::library_scan::spawn(&app);
}

/// 在系统文件管理器里打开当前页签对应的内容目录。
///
/// 打开动作在后台线程执行；目录创建失败时返回 `io`，资源管理器启动失败
/// 只写日志（用户侧表现为没有窗口弹出）。
#[tauri::command]
pub async fn lib_open_dir(kind: Option<String>, app: AppHandle) -> Result<(), CommandError> {
    let kind = ui::kind_arg(kind.as_deref());
    let dir = crate::app::library_scan::content_dir(&app, kind);
    std::fs::create_dir_all(&dir)
        .map_err(|err| DomainError::new("io", format!("创建内容目录失败：{err}")))?;
    // open_path 在 Windows 上会阻塞到资源管理器响应，必须放后台线程执行，
    // 否则会堵死主线程命令队列，导致后续所有同步命令超时。
    let open_app = app.clone();
    let open_dir = dir.to_string_lossy().into_owned();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_opener::OpenerExt;
        if let Err(err) = open_app.opener().open_path(&open_dir, None::<&str>) {
            eprintln!("[library] 打开内容目录失败 {open_dir}：{err}");
        } else {
            eprintln!("[library] 已打开内容目录 {open_dir}");
        }
    });
    Ok(())
}

/// 预览一条内容：进入锁屏预览。
#[tauri::command]
pub fn lib_preview(
    id: String,
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let fallback = ui::kind_arg(kind.as_deref());
    let request = {
        let guard = state::lock(&state);
        rules::preview_request(&guard, &id)
    };
    let kind = match request {
        Some((kind, request)) => {
            engine::open_preview(&app, request);
            kind
        }
        None => fallback,
    };
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::view(&guard, &mut ui, kind)
    };
    publish(&app, kind);
    Ok(view)
}

/// 设为默认锁屏视频。
#[tauri::command]
pub fn lib_bind(
    id: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let outcome = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::bind(&mut guard, &mut ui, &id)
    };
    let (view, changed) = match outcome {
        Ok(result) => result,
        Err(err) => {
            ui::toast(
                &app,
                ToastKind::Warn,
                "无法设为锁屏视频",
                err.message.clone(),
            );
            publish(&app, LibraryKind::Video);
            return Err(err);
        }
    };
    ui::finish(&app, &changed)?;
    ui::toast(
        &app,
        ToastKind::Ok,
        "已设为锁屏视频",
        "锁屏播放器会优先播放它。",
    );
    publish(&app, LibraryKind::Video);
    Ok(view)
}

/// 删除一条内容。
#[tauri::command]
pub fn lib_delete(
    id: String,
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let fallback = ui::kind_arg(kind.as_deref());
    let outcome = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::delete(&mut guard, &mut ui, &id)
    };
    let (view, changed) = match outcome {
        Ok(result) => result,
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "无法删除内容", err.message.clone());
            publish(&app, fallback);
            return Err(err);
        }
    };
    ui::finish(&app, &changed)?;
    let kind = view.kind;
    publish(&app, kind);
    // 扫描式内容库：删条目等价于删文件，再重扫一次让其它窗口的清单跟上。
    if crate::app::library_scan::delete_entry_file(&app, &id).is_some() {
        ui::toast(
            &app,
            ToastKind::Ok,
            "文件已删除",
            "该文件已从内容文件夹直接删除，并重新扫描。",
        );
        crate::app::library_scan::spawn(&app);
    }
    Ok(view)
}

/// 改写内容标题。
#[tauri::command]
pub fn lib_field(
    id: String,
    field: String,
    value: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let outcome = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::field(&mut guard, &mut ui, &id, &field, &value)
    };
    let (view, empty, changed) = match outcome {
        Ok(result) => result,
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "内容无法更新", err.message.clone());
            publish(&app, LibraryKind::Video);
            return Err(err);
        }
    };
    ui::finish(&app, &changed)?;
    let kind = view.kind;
    if empty {
        ui::toast(&app, ToastKind::Warn, "标题不能为空", "保留原标题不变。");
    } else {
        ui::toast(
            &app,
            ToastKind::Ok,
            "内容已更新",
            view.detail
                .as_ref()
                .map(|d| d.title.clone())
                .unwrap_or_default(),
        );
    }
    publish(&app, kind);
    Ok(view)
}
