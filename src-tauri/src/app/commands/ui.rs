//! 命令层共用的界面态、视图拼装与落盘收尾。
//!
//! 草稿设置与草稿提醒只属于设置中心窗口，不进 [`crate::domain::model::SharedData`]；
//! 内容库的搜索词与选中项同样是纯界面状态。它们统一放在本模块的 [`UiState`]，
//! 由 `settings_cmd`、`reminder_cmd`、`library_cmd` 三个命令模块共享。
//!
//! 视图形状与 `src/api/types.ts` 逐字对应；文案拼装复用 [`crate::domain::text`]，
//! 避免界面与后端各写一份。

use std::sync::{LazyLock, Mutex, MutexGuard};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::app::commands::data_cmd::DataChanged;
use crate::app::state::{self, AppState};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::model::{
    AppConfig, CommandError, DurationUnit, Id, Library, LibraryItem, LibraryKind, Reminder,
    SharedData, ThemeMode, ToastConfig, ToastKind,
};
use crate::domain::text;

/// 应用版本号，界面「当前版本」与更新提示共用。
pub const APP_VERSION: &str = "1.4.2";

/// 内容文件夹的默认展示路径，与种子数据里的内容目录一致。
pub const DEFAULT_LIBRARY_DIR: &str = "C:\\Users\\你\\Documents\\简颉\\library";

/// 背景图详情区的用途说明，与 Mock 逐字一致。
const IMAGE_USAGE: &str = "作为锁屏与弹窗的背景图，锁屏时会从内容管理里随机轮换。";

/// 设置中心的界面态：草稿、导出文本与内容库页签状态。
#[derive(Debug)]
pub struct UiState {
    /// 是否已经从共享数据播种过草稿。
    pub seeded: bool,
    /// 播种时共享数据是否已初始化；未初始化时等后端播种完成后再播种一次。
    pub seed_initialized: bool,
    /// 编辑中的设置。
    pub config_draft: Option<AppConfig>,
    /// 编辑中的提醒列表。
    pub reminders_draft: Option<Vec<Reminder>>,
    /// 最近一次 `cfg-export` 生成的文本。
    pub export_text: String,
    /// 内容文件夹路径，`lib-path` 选择后更新。
    pub library_dir: String,
    /// 提醒管理当前选中的提醒 id。
    pub selected_reminder: Option<Id>,
    /// 视频页签的搜索词。
    pub query_video: String,
    /// 背景图页签的搜索词。
    pub query_image: String,
    /// 视频页签的选中项。
    pub select_video: Id,
    /// 背景图页签的选中项。
    pub select_image: Id,
    /// 生成临时 id 用的自增序号。
    pub seq: u64,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            seeded: false,
            seed_initialized: false,
            config_draft: None,
            reminders_draft: None,
            export_text: String::new(),
            library_dir: DEFAULT_LIBRARY_DIR.to_string(),
            selected_reminder: None,
            query_video: String::new(),
            query_image: String::new(),
            select_video: String::new(),
            select_image: String::new(),
            seq: 0,
        }
    }
}

impl UiState {
    /// 生成一个进程内不重复的实体 id。
    pub fn next_id(&mut self, prefix: &str) -> Id {
        self.seq += 1;
        format!("{prefix}-{}-{}", engine::now_ms(), self.seq)
    }
}

/// 进程内唯一的界面态。
static UI: LazyLock<Mutex<UiState>> = LazyLock::new(|| Mutex::new(UiState::default()));

/// 取界面态锁；锁中毒时继续用内部数据。
pub fn lock_ui() -> MutexGuard<'static, UiState> {
    UI.lock().unwrap_or_else(|poison| {
        eprintln!("[ui] UiState 锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    })
}

/// 首次使用时从共享数据播种草稿。
///
/// 共享数据在播种前还没初始化（后端尚未播种）时，等初始化完成后再播种一次；
/// 之后草稿就是唯一事实源，外部提交不会覆盖未保存的改动。
pub fn ensure(state: &AppState, ui: &mut UiState) {
    let data = state.store.data();
    let initialized = data.is_some();
    if ui.seeded && (ui.seed_initialized || !initialized) {
        return;
    }
    match data {
        Some(data) => {
            ui.config_draft = Some(data.config_saved.clone());
            ui.reminders_draft = Some(data.reminders_saved.clone());
        }
        None => {
            if ui.config_draft.is_none() {
                ui.config_draft = Some(AppConfig::default());
            }
            if ui.reminders_draft.is_none() {
                ui.reminders_draft = Some(Vec::new());
            }
        }
    }
    ui.seeded = true;
    ui.seed_initialized = initialized;
}

/// 编辑中的设置。
pub fn config_draft(ui: &mut UiState) -> &mut AppConfig {
    ui.config_draft.get_or_insert_with(AppConfig::default)
}

/// 编辑中的提醒列表。
pub fn reminders_draft(ui: &mut UiState) -> &mut Vec<Reminder> {
    ui.reminders_draft.get_or_insert_with(Vec::new)
}

/// 上次保存的设置。
pub fn config_saved(state: &AppState) -> AppConfig {
    state
        .store
        .data()
        .map(|data| data.config_saved.clone())
        .unwrap_or_default()
}

/// 上次保存的提醒列表。
pub fn reminders_saved(state: &AppState) -> Vec<Reminder> {
    state
        .store
        .data()
        .map(|data| data.reminders_saved.clone())
        .unwrap_or_default()
}

/// 内容库；未初始化时为空库。
pub fn library(state: &AppState) -> Library {
    engine::library_of(state)
}

/// 用当前草稿拼出设置中心视图。
pub fn settings_view(state: &AppState, ui: &mut UiState) -> SettingsView {
    ensure(state, ui);
    let draft = config_draft(ui).clone();
    let reminders = reminders_draft(ui).clone();
    let saved = config_saved(state);
    let saved_reminders = reminders_saved(state);
    let applied = state
        .store
        .data()
        .map(|data| data.config_applied.clone())
        .unwrap_or_default();
    let pause_status_text = state
        .scheduler
        .view(&engine::config_of(state), engine::now_ms())
        .pause_status_text;
    let dirty = crate::domain::settings::is_dirty(&draft, &saved, &reminders, &saved_reminders);
    SettingsView {
        config: draft,
        dirty,
        pause_status_text,
        library_dir: ui.library_dir.clone(),
        version: APP_VERSION.to_string(),
        export_text: ui.export_text.clone(),
        applied_theme_mode: applied.theme_mode,
    }
}

/// 用当前草稿拼出提醒管理视图。
pub fn reminders_view(state: &AppState, ui: &mut UiState) -> RemindersView {
    ensure(state, ui);
    let list = reminders_draft(ui).clone();
    let selected_id = match &ui.selected_reminder {
        Some(id) if list.iter().any(|item| item.id == *id) => id.clone(),
        _ => list.first().map(|item| item.id.clone()).unwrap_or_default(),
    };
    let view_items = list
        .iter()
        .map(|reminder| ReminderView {
            reminder: reminder.clone(),
            schedule_text: text::schedule_text(reminder),
            kind_label: kind_label(reminder),
            gap_display: display_amount(reminder, DisplayField::Gap),
            advance_display: display_amount(reminder, DisplayField::Advance),
        })
        .collect();
    let lib = library(state);
    RemindersView {
        reminders: view_items,
        selected_id,
        can_delete_selected: list.len() >= 2,
        videos: content_options(&lib, LibraryKind::Video),
        backgrounds: content_options(&lib, LibraryKind::Image),
    }
}

/// 用当前内容库拼出指定页签的视图。
pub fn library_view(state: &AppState, ui: &mut UiState, kind: LibraryKind) -> LibraryResultView {
    let lib = library(state);
    let query = query_of(ui, kind).to_string();
    let items: Vec<LibraryItem> = crate::domain::library::visible_items(&lib, kind, &query)
        .into_iter()
        .cloned()
        .collect();
    if !items.iter().any(|item| item.id == *selection_of(ui, kind)) {
        let fallback = items
            .first()
            .map(|item| item.id.clone())
            .unwrap_or_default();
        *selection_of_mut(ui, kind) = fallback;
    }
    let selected = items
        .iter()
        .find(|item| item.id == *selection_of(ui, kind))
        .cloned();
    let default_video = crate::domain::library::default_video(&lib);
    let default_video_title = default_video
        .map(|item| item.title.clone())
        .unwrap_or_else(|| "未指定".to_string());
    let is_video = kind == LibraryKind::Video;
    let count = items.len();
    let selected_id = selected
        .as_ref()
        .map(|item| item.id.clone())
        .unwrap_or_default();
    LibraryResultView {
        items,
        default_video_id: lib.default_video_id.clone(),
        default_video_title: default_video_title.clone(),
        dir_path: ui.library_dir.clone(),
        kind,
        query,
        selected_id,
        count_text: format!("{count} 条内容"),
        hint_text: if is_video {
            format!("锁屏播放：{default_video_title} · 带「锁屏」标记的视频会优先出现")
        } else {
            "图片作为整屏背景图，锁屏时随机轮换".to_string()
        },
        import_label: if is_video {
            "导入视频"
        } else {
            "导入图片"
        }
        .to_string(),
        search_placeholder: if is_video {
            "搜索视频"
        } else {
            "搜索背景图"
        }
        .to_string(),
        list_label: if is_video {
            "视频列表"
        } else {
            "背景图列表"
        }
        .to_string(),
        detail_label: if is_video {
            "视频详情"
        } else {
            "背景图详情"
        }
        .to_string(),
        detail: selected.as_ref().map(|item| library_detail(&lib, item)),
    }
}

/// 指定页签的搜索词。
pub fn query_of(ui: &UiState, kind: LibraryKind) -> &str {
    match kind {
        LibraryKind::Video => &ui.query_video,
        LibraryKind::Image => &ui.query_image,
    }
}

/// 指定页签的搜索词，可写。
pub fn query_of_mut(ui: &mut UiState, kind: LibraryKind) -> &mut String {
    match kind {
        LibraryKind::Video => &mut ui.query_video,
        LibraryKind::Image => &mut ui.query_image,
    }
}

/// 指定页签的选中项。
pub fn selection_of(ui: &UiState, kind: LibraryKind) -> &Id {
    match kind {
        LibraryKind::Video => &ui.select_video,
        LibraryKind::Image => &ui.select_image,
    }
}

/// 指定页签的选中项，可写。
pub fn selection_of_mut(ui: &mut UiState, kind: LibraryKind) -> &mut Id {
    match kind {
        LibraryKind::Video => &mut ui.select_video,
        LibraryKind::Image => &mut ui.select_image,
    }
}

/// 把命令入参收窄成页面类型；非法或缺省时用视频页签。
pub fn kind_arg(kind: Option<&str>) -> LibraryKind {
    match kind {
        Some("image") => LibraryKind::Image,
        _ => LibraryKind::Video,
    }
}

/// 把数据提交到共享仓库，返回变化的域名。
///
/// # Errors
/// 版本号与后端不一致时返回 `stale`；这里的基准取当前版本，正常不会发生。
pub fn update_store<F>(state: &mut AppState, mutate: F) -> Result<Vec<String>, CommandError>
where
    F: FnOnce(&mut SharedData),
{
    let Some(mut data) = state.store.data().cloned() else {
        return Ok(Vec::new());
    };
    mutate(&mut data);
    let base = state.store.snapshot().revision;
    let (_, changed) = state.store.commit(base, data)?;
    Ok(changed)
}

/// 提交后的收尾：落盘、重排提醒、刷新托盘并广播快照。
///
/// 内存里的提交已经生效，所以即使落盘失败也仍然广播快照并推一条警告提示条；
/// 错误照常返回给调用方，让命令以 `storage` 失败收场，不静默吞掉。
///
/// # Errors
/// 落盘失败时返回 [`CommandError`]，错误码 `storage`。
pub fn finish(app: &AppHandle, changed: &[String]) -> Result<(), CommandError> {
    if changed.is_empty() {
        return Ok(());
    }
    let saved = persist(app, changed);
    engine::after_data_changed(app, changed);
    broadcast_data(app);
    if let Err(err) = &saved {
        toast(
            app,
            ToastKind::Warn,
            "保存到磁盘失败",
            format!("{}；本次改动只在内存中生效。", err.message),
        );
    }
    saved.map_err(CommandError::from)
}

/// 把发生变化的域写到配置目录。
fn persist(app: &AppHandle, domains: &[String]) -> Result<(), DomainError> {
    let manager = app.state::<Mutex<AppState>>();
    let guard = state::lock(&manager);
    guard.store.save_domains(domains)
}

/// 广播共享数据快照。
fn broadcast_data(app: &AppHandle) {
    let manager = app.state::<Mutex<AppState>>();
    let snapshot = state::lock(&manager).store.snapshot();
    let payload = DataChanged {
        revision: snapshot.revision,
        initialized: snapshot.initialized,
        data: snapshot.data,
        source: String::new(),
    };
    if let Err(err) = app.emit(events::DATA_CHANGED, payload) {
        eprintln!("[cmd] 广播快照失败：{err}");
    }
}

/// 推一条提示条。
pub fn toast(app: &AppHandle, kind: ToastKind, title: impl Into<String>, body: impl Into<String>) {
    engine::push_toast(
        app,
        ToastConfig {
            kind: Some(kind),
            title: title.into(),
            body: Some(body.into()),
            sticky: None,
            action_label: None,
            action_act: None,
            action_args: None,
        },
    );
}

/// 推一条带操作按钮的提示条。
pub fn toast_action(
    app: &AppHandle,
    kind: ToastKind,
    title: impl Into<String>,
    body: impl Into<String>,
    action_label: impl Into<String>,
    action_act: impl Into<String>,
    action_args: Value,
) {
    engine::push_toast(
        app,
        ToastConfig {
            kind: Some(kind),
            title: title.into(),
            body: Some(body.into()),
            sticky: None,
            action_label: Some(action_label.into()),
            action_act: Some(action_act.into()),
            action_args: Some(action_args),
        },
    );
}

/// 写入系统剪贴板；失败时返回 `false` 由界面提示手动复制。
pub fn write_clipboard(text: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = match Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Set-Clipboard -Value ([Console]::In.ReadToEnd())",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(err) => {
                eprintln!("[cmd] 启动剪贴板进程失败：{err}");
                return false;
            }
        };
        if let Some(mut stdin) = child.stdin.take()
            && let Err(err) = stdin.write_all(text.as_bytes())
        {
            eprintln!("[cmd] 写入剪贴板失败：{err}");
            return false;
        }
        child.wait().map(|status| status.success()).unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
        false
    }
}

/// 提醒类型的中文名。
fn kind_label(reminder: &Reminder) -> String {
    match reminder.kind {
        crate::domain::model::ReminderKind::Lock => "锁屏",
        crate::domain::model::ReminderKind::Popup => "弹窗",
    }
    .to_string()
}

/// 时长字段的两种展示口径。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisplayField {
    /// 间隔，以分钟存储。
    Gap,
    /// 提前时间，以秒存储。
    Advance,
}

/// 按显示单位换算一个时长字段的输入值，保留两位小数。
fn display_amount(reminder: &Reminder, field: DisplayField) -> f64 {
    let (unit, base) = match field {
        DisplayField::Gap => (
            reminder.gap_unit.unwrap_or(DurationUnit::Min),
            f64::from(reminder.gap),
        ),
        DisplayField::Advance => (
            reminder.advance_unit.unwrap_or(DurationUnit::Min),
            f64::from(reminder.advance),
        ),
    };
    let value = match (field, unit) {
        (DisplayField::Gap, DurationUnit::Hour) => base / 60.0,
        (DisplayField::Gap, DurationUnit::Sec) => base * 60.0,
        (DisplayField::Gap, DurationUnit::Min) => base,
        (DisplayField::Advance, DurationUnit::Hour) => base / 3600.0,
        (DisplayField::Advance, DurationUnit::Min) => base / 60.0,
        (DisplayField::Advance, DurationUnit::Sec) => base,
    };
    (value * 100.0).round() / 100.0
}

/// 下拉里的内容选项。
fn content_options(library: &Library, kind: LibraryKind) -> Vec<ContentOption> {
    library
        .items
        .iter()
        .filter(|item| item.kind == kind)
        .map(|item| ContentOption {
            id: item.id.clone(),
            title: item.title.clone(),
        })
        .collect()
}

/// 组装一条内容的详情区数据。
fn library_detail(library: &Library, item: &LibraryItem) -> LibraryDetailView {
    let is_video = item.kind == LibraryKind::Video;
    let bound = is_video && library.default_video_id.as_deref() == Some(item.id.as_str());
    LibraryDetailView {
        id: item.id.clone(),
        kind: item.kind,
        type_label: if is_video { "视频" } else { "背景图" }.to_string(),
        title: item.title.clone(),
        preview_src: if is_video {
            item.cover.clone()
        } else {
            item.src.clone()
        },
        preview_alt: if item.alt.is_empty() {
            item.title.clone()
        } else {
            item.alt.clone()
        },
        meta_label: if is_video {
            "时长与来源"
        } else {
            "用途"
        }
        .to_string(),
        meta_text: if is_video {
            format!("{} · 本地文件", text::fmt_clock(f64::from(item.duration)))
        } else {
            IMAGE_USAGE.to_string()
        },
        show_bind: is_video,
        can_bind: is_video && !bound,
        bind_label: if bound {
            "已用于锁屏"
        } else {
            "设为锁屏视频"
        }
        .to_string(),
        delete_label: format!("删除{}", item.title),
    }
}

/// 设置中心视图。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// 编辑中的设置。
    pub config: AppConfig,
    /// 是否存在未保存改动。
    pub dirty: bool,
    /// 暂停状态文字。
    pub pause_status_text: String,
    /// 内容文件夹路径。
    pub library_dir: String,
    /// 版本号文案。
    pub version: String,
    /// 最近一次导出的配置文本。
    pub export_text: String,
    /// 已生效的配色模式。
    pub applied_theme_mode: ThemeMode,
}

/// 提醒列表项：提醒本体加上派生的展示字段。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderView {
    /// 提醒本体，字段平铺。
    #[serde(flatten)]
    pub reminder: Reminder,
    /// 节奏文案。
    pub schedule_text: String,
    /// 类型文案。
    pub kind_label: String,
    /// 按显示单位换算后的间隔输入值。
    pub gap_display: f64,
    /// 按显示单位换算后的提前时间输入值。
    pub advance_display: f64,
}

/// 提醒编辑区下拉里的内容选项。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentOption {
    /// 内容 id。
    pub id: Id,
    /// 内容名称。
    pub title: String,
}

/// 提醒管理整页视图。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemindersView {
    /// 全部提醒。
    pub reminders: Vec<ReminderView>,
    /// 当前选中的提醒 id。
    pub selected_id: Id,
    /// 选中项是否允许删除。
    pub can_delete_selected: bool,
    /// 可选视频。
    pub videos: Vec<ContentOption>,
    /// 可选背景图。
    pub backgrounds: Vec<ContentOption>,
}

/// 内容库详情区。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDetailView {
    /// 内容 id。
    pub id: Id,
    /// 内容类型。
    pub kind: LibraryKind,
    /// 类型文案。
    pub type_label: String,
    /// 标题。
    pub title: String,
    /// 预览图地址。
    pub preview_src: String,
    /// 预览图替代文本。
    pub preview_alt: String,
    /// 来源说明标签。
    pub meta_label: String,
    /// 来源说明正文。
    pub meta_text: String,
    /// 是否显示绑定按钮。
    pub show_bind: bool,
    /// 绑定按钮是否可点。
    pub can_bind: bool,
    /// 绑定按钮文案。
    pub bind_label: String,
    /// 删除按钮的无障碍文案。
    pub delete_label: String,
}

/// 内容库整页视图，含页签、搜索与详情。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryResultView {
    /// 当前页签下的条目。
    pub items: Vec<LibraryItem>,
    /// 默认锁屏视频 id。
    pub default_video_id: Option<Id>,
    /// 默认锁屏视频标题。
    pub default_video_title: String,
    /// 内容文件夹路径。
    pub dir_path: String,
    /// 当前页签。
    pub kind: LibraryKind,
    /// 当前搜索词。
    pub query: String,
    /// 当前选中内容 id。
    pub selected_id: Id,
    /// 条数文案。
    pub count_text: String,
    /// 说明行文案。
    pub hint_text: String,
    /// 导入按钮文案。
    pub import_label: String,
    /// 搜索框提示语。
    pub search_placeholder: String,
    /// 列表无障碍标签。
    pub list_label: String,
    /// 详情区无障碍标签。
    pub detail_label: String,
    /// 选中内容详情。
    pub detail: Option<LibraryDetailView>,
}
