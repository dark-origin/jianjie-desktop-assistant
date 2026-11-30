//! 内容库命令：页签视图、搜索与选中、演示导入、绑定、删除与标题编辑。
//!
//! 内容库与默认锁屏视频属于共享数据，绑定与删除会立即提交并同步三份设置副本；
//! 搜索词与选中项是纯界面状态，存在 [`crate::app::commands::ui::UiState`]。

use std::sync::Mutex;

use serde_json::json;
use tauri::{AppHandle, Manager, State};

use crate::app::commands::ui::{self, LibraryResultView, UiState};
use crate::app::state::{self, AppState};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::library as lib_rules;
use crate::domain::model::{
    CommandError, Id, LibraryItem, LibraryKind, PreviewRequest, Reminder, SessionKind, ToastKind,
};
use crate::domain::pick::RANDOM_CONTENT;
use crate::domain::settings;

/// 演示导入的固定封面，与 Mock 一致。
const IMPORT_COVER: &str = "/assets/stock/tea.jpg";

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

    /// 导入提示条的文案。
    pub fn import_prompt(kind: LibraryKind) -> ImportPrompt {
        ImportPrompt {
            title: "选择要导入的文件",
            body: "支持 MP4、WebM、JPG、PNG；导入后自动生成封面。",
            action_label: match kind {
                LibraryKind::Video => "模拟导入一条视频",
                LibraryKind::Image => "模拟导入一张背景图",
            },
        }
    }

    /// 导入提示条按钮要执行的命令入参。
    pub fn import_args(kind: LibraryKind) -> serde_json::Value {
        json!({ "kind": kind_text(kind) })
    }

    /// 按页签加一条示例内容，放在列表最前并选中。
    ///
    /// # Errors
    /// 编号重复或内容不合法时返回领域错误。
    pub fn import_done(
        state: &mut AppState,
        ui: &mut UiState,
        kind: LibraryKind,
    ) -> Result<(LibraryResultView, Vec<String>), CommandError> {
        let id = ui.next_id(if kind == LibraryKind::Video { "v" } else { "b" });
        let item = demo_item(kind, id);
        let mut lib = ui::library(state);
        lib_rules::import(&mut lib, item.clone())?;
        let changed = ui::update_store(state, |data| data.library = lib)?;
        *ui::query_of_mut(ui, kind) = String::new();
        *ui::selection_of_mut(ui, kind) = item.id;
        Ok((ui::library_view(state, ui, kind), changed))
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

    /// 按页签构造演示导入条目。
    fn demo_item(kind: LibraryKind, id: Id) -> LibraryItem {
        match kind {
            LibraryKind::Video => LibraryItem {
                id,
                kind,
                title: "新导入的视频".to_string(),
                cover: IMPORT_COVER.to_string(),
                src: String::new(),
                duration: 240,
                tip: "刚刚导入的内容，先看一遍再绑定到提醒".to_string(),
                alt: "视频封面占位图".to_string(),
            },
            LibraryKind::Image => LibraryItem {
                id,
                kind,
                title: "新导入的背景图".to_string(),
                cover: IMPORT_COVER.to_string(),
                src: IMPORT_COVER.to_string(),
                duration: 0,
                tip: String::new(),
                alt: "背景图占位图".to_string(),
            },
        }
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

/// 弹出演示导入提示条。
#[tauri::command]
pub fn lib_import(
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let kind = ui::kind_arg(kind.as_deref());
    let prompt = rules::import_prompt(kind);
    let view = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::view(&guard, &mut ui, kind)
    };
    ui::toast_action(
        &app,
        ToastKind::Warn,
        prompt.title,
        prompt.body,
        prompt.action_label,
        "lib-import-done",
        rules::import_args(kind),
    );
    Ok(view)
}

/// 完成演示导入：加一条示例内容并选中。
#[tauri::command]
pub fn lib_import_done(
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LibraryResultView, CommandError> {
    let kind = ui::kind_arg(kind.as_deref());
    let (view, changed) = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::import_done(&mut guard, &mut ui, kind)?
    };
    ui::finish(&app, &changed)?;
    publish(&app, kind);
    let (title, body) = if kind == LibraryKind::Video {
        ("已导入 1 个视频", "新导入的视频 · 04:00")
    } else {
        ("已导入 1 张背景图", "新导入的背景图")
    };
    ui::toast(&app, ToastKind::Ok, title, body);
    Ok(view)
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
