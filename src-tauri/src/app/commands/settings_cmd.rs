//! 设置中心命令：草稿改写、保存/应用/取消、稍后选项、热键、导出导入与复制。
//!
//! 规则全部来自 [`crate::domain::settings`]；本文件只做「入参 → 草稿 → 提交 → 广播」。
//! 草稿与导出文本存在 [`crate::app::commands::ui::UiState`]，每次改完先写回草稿，
//! 只有保存/应用/取消、即时生效项与重置会提交到共享数据。

use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::app::commands::reminder_cmd;
use crate::app::commands::ui::{self, SettingsView, UiState};
use crate::app::media::{self, CueKind, CueSink};
use crate::app::state::{self, AppState};
use crate::app::{engine, events};
use crate::domain::error::DomainError;
use crate::domain::model::{
    AppConfig, CommandError, ExitMethod, Lang, PopupPosition, PauseSource, Reminder, ReminderKind,
    ThemeMode, ToastKind, TrayStyle,
};
use crate::domain::settings::{self, FlagKey, HotkeyKey, SettingValue};

/// 设置草稿的纯规则与提交逻辑，命令包装与集成测试共用。
pub mod rules {
    use super::*;

    /// 当前设置视图。
    pub fn view(state: &AppState, ui: &mut UiState) -> SettingsView {
        ui::settings_view(state, ui)
    }

    /// 翻转一个布尔开关；未知键不生效。
    pub fn flag(state: &mut AppState, ui: &mut UiState, key: &str) -> SettingsView {
        ui::ensure(state, ui);
        if let Some(key) = parse_flag(key) {
            settings::toggle_flag(ui::config_draft(ui), key);
        }
        ui::settings_view(state, ui)
    }

    /// 写入一个设置取值；配色与弹窗位置同时写进已生效副本并提交。
    ///
    /// # Errors
    /// 暂停时段不是完整 `HH:MM` 时返回 `invalid-time`，草稿保持不变。
    pub fn value(
        state: &mut AppState,
        ui: &mut UiState,
        key: &str,
        raw: &Value,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        // 「开机自启」是系统级即时项：写到系统里才有意义，所以同时写进草稿与
        // 已生效副本；注册表联动由提交后的 after_data_changed 完成（需求 R02-07）。
        if key == "autoStart" {
            return flag_value(state, ui, raw);
        }
        let Some(change) = parse_setting(key, raw) else {
            return Ok((ui::settings_view(state, ui), Vec::new()));
        };
        let mut draft = ui::config_draft(ui).clone();
        let mut applied = ui::config_saved(state);
        if let Some(data) = state.store.data() {
            applied = data.config_applied.clone();
        }
        let before = applied.clone();
        settings::write_value(&mut draft, &mut applied, change)?;
        *ui::config_draft(ui) = draft;
        let changed = if applied == before {
            Vec::new()
        } else {
            ui::update_store(state, |data| data.config_applied = applied)?
        };
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 写入「开机自启」开关的指定值。
    ///
    /// 草稿与已生效副本一起写；取消时按已生效副本还原，注册表也随之回退。
    fn flag_value(
        state: &mut AppState,
        ui: &mut UiState,
        raw: &Value,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        let Some(enabled) = raw.as_bool() else {
            return Ok((ui::settings_view(state, ui), Vec::new()));
        };
        settings::set_flag(ui::config_draft(ui), FlagKey::AutoStart, enabled);
        let mut applied = ui::config_saved(state);
        if let Some(data) = state.store.data() {
            applied = data.config_applied.clone();
        }
        if applied.auto_start == enabled {
            return Ok((ui::settings_view(state, ui), Vec::new()));
        }
        applied.auto_start = enabled;
        if !enabled {
            // 需求 R02-07：关掉开机自启时，已生效的「启动后仅在托盘运行」一起关掉。
            applied.tray_only = false;
        }
        let changed = ui::update_store(state, |data| data.config_applied = applied)?;
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 写入提示音开关取值；只接受两个提示音开关。
    pub fn value_flag(
        state: &mut AppState,
        ui: &mut UiState,
        key: &str,
        value: Option<bool>,
    ) -> SettingsView {
        ui::ensure(state, ui);
        if let Some(flag) = parse_flag(key) {
            let config = ui::config_draft(ui);
            match flag {
                FlagKey::CueStart => config.cue_start = value.unwrap_or(!config.cue_start),
                FlagKey::CueEnd => config.cue_end = value.unwrap_or(!config.cue_end),
                _ => {}
            }
        }
        ui::settings_view(state, ui)
    }

    /// 试听提示音：按草稿的开关与提醒音量播放开始音或结束音（需求 R02-14）。
    ///
    /// 播放失败只记一条错误日志：试听是界面上的一次点击，不该让命令失败。
    pub fn cue_play(
        state: &mut AppState,
        ui: &mut UiState,
        kind: CueKind,
        sink: &dyn CueSink,
    ) -> SettingsView {
        ui::ensure(state, ui);
        let config = ui::config_draft(ui).clone();
        if let Err(err) = media::play_cue_with(&config, kind, sink) {
            eprintln!("[settings] 试听提示音失败：{err}");
        }
        ui::settings_view(state, ui)
    }

    /// 开始录入一组热键；返回视图与是否为合法热键项。
    pub fn hotkey_begin(
        state: &mut AppState,
        ui: &mut UiState,
        key: &str,
    ) -> (SettingsView, bool) {
        ui::ensure(state, ui);
        let known = parse_hotkey(key).is_some();
        (ui::settings_view(state, ui), known)
    }

    /// 写入一组热键；校验失败时草稿保持不变。
    ///
    /// # Errors
    /// 组合键不合法时返回对应的领域错误，消息可直接展示。
    pub fn hotkey_set(
        state: &mut AppState,
        ui: &mut UiState,
        key: &str,
        parts: &[String],
    ) -> Result<SettingsView, DomainError> {
        ui::ensure(state, ui);
        if let Some(key) = parse_hotkey(key) {
            settings::set_hotkey(ui::config_draft(ui), key, parts)?;
        }
        Ok(ui::settings_view(state, ui))
    }

    /// 添加一个稍后选项。
    ///
    /// # Errors
    /// 已有 6 个选项时返回 `snooze-full`。
    pub fn snooze_add(state: &mut AppState, ui: &mut UiState) -> Result<SettingsView, DomainError> {
        ui::ensure(state, ui);
        settings::snooze_add(ui::config_draft(ui))?;
        Ok(ui::settings_view(state, ui))
    }

    /// 删除一个稍后选项。
    ///
    /// # Errors
    /// 下标越界返回 `snooze-index`；只剩一个返回 `snooze-last`。
    pub fn snooze_del(
        state: &mut AppState,
        ui: &mut UiState,
        index: usize,
    ) -> Result<SettingsView, DomainError> {
        ui::ensure(state, ui);
        settings::snooze_remove(ui::config_draft(ui), index)?;
        Ok(ui::settings_view(state, ui))
    }

    /// 改写一个稍后选项的分钟数。
    ///
    /// # Errors
    /// 下标越界返回 `snooze-index`。
    pub fn snooze_set(
        state: &mut AppState,
        ui: &mut UiState,
        index: usize,
        minutes: i64,
    ) -> Result<SettingsView, DomainError> {
        ui::ensure(state, ui);
        settings::snooze_set(ui::config_draft(ui), index, minutes)?;
        Ok(ui::settings_view(state, ui))
    }

    /// 恢复默认稍后选项。
    pub fn snooze_reset(state: &mut AppState, ui: &mut UiState) -> SettingsView {
        ui::ensure(state, ui);
        settings::snooze_reset(ui::config_draft(ui));
        ui::settings_view(state, ui)
    }

    /// 切换暂停与恢复全部提醒。
    pub fn pause_toggle(state: &mut AppState, ui: &mut UiState) -> SettingsView {
        let config = engine::config_of(state);
        if state.scheduler.is_paused() {
            state.scheduler.resume_by_user(&config, engine::now_ms());
        } else {
            state.scheduler.pause(PauseSource::Manual, &config);
        }
        ui::settings_view(state, ui)
    }

    /// 保存：草稿记为保存基线，提醒草稿记为保存快照。
    ///
    /// # Errors
    /// 共享数据还未初始化时不写仓库，直接返回视图。
    pub fn save(
        state: &mut AppState,
        ui: &mut UiState,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let draft = ui::config_draft(ui).clone();
        let reminders = ui::reminders_draft(ui).clone();
        let mut saved = ui::config_saved(state);
        let mut applied = saved.clone();
        if let Some(data) = state.store.data() {
            applied = data.config_applied.clone();
        }
        let mut reminders_saved = ui::reminders_saved(state);
        settings::save(
            &draft,
            &mut saved,
            &mut applied,
            &reminders,
            &mut reminders_saved,
        );
        let changed = ui::update_store(state, |data| {
            data.config_saved = saved;
            data.config_applied = applied;
            data.reminders_saved = reminders_saved;
        })?;
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 应用：立刻生效，但保留未保存标记。
    ///
    /// # Errors
    /// 共享数据还未初始化时不写仓库，直接返回视图。
    pub fn apply(
        state: &mut AppState,
        ui: &mut UiState,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let draft = ui::config_draft(ui).clone();
        let mut applied = draft.clone();
        let before = state
            .store
            .data()
            .map(|data| data.config_applied.clone())
            .unwrap_or_default();
        settings::apply(&draft, &mut applied);
        let changed = if applied == before {
            Vec::new()
        } else {
            ui::update_store(state, |data| data.config_applied = applied)?
        };
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 取消：读回上次保存的设置与提醒。
    ///
    /// # Errors
    /// 共享数据还未初始化时不写仓库，直接返回视图。
    pub fn cancel(
        state: &mut AppState,
        ui: &mut UiState,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let saved = ui::config_saved(state);
        let reminders_saved = ui::reminders_saved(state);
        let mut draft = saved.clone();
        let mut applied = saved.clone();
        let mut reminders = reminders_saved.clone();
        let outcome = settings::cancel(
            &saved,
            &mut draft,
            &mut applied,
            &reminders_saved,
            &mut reminders,
        );
        *ui::config_draft(ui) = draft;
        *ui::reminders_draft(ui) = reminders;
        ui.selected_reminder = None;
        // 需求 R02-06：分组行数属于取消范围，看板域要跟着回到上次保存的值。
        let changed = ui::update_store(state, |data| {
            data.config_applied = applied;
            write_board_lines(&mut data.board, outcome.board_lines);
        })?;
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 重置全部配置：设置与提醒恢复出厂默认，看板、今日与内容库保持原样。
    ///
    /// # Errors
    /// 共享数据还未初始化时不写仓库，直接返回视图。
    pub fn reset(
        state: &mut AppState,
        ui: &mut UiState,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        let defaults = AppConfig::default();
        let baseline = baseline_reminders();
        let mut saved = defaults.clone();
        let mut draft = defaults.clone();
        let mut applied = defaults.clone();
        let mut reminders = baseline.clone();
        let mut reminders_saved = baseline.clone();
        // 内容文件夹是用户选定的内容库位置，重置设置不应把它挪回默认目录。
        let content_dir = ui::config_saved(state).content_dir;
        settings::reset(
            &defaults,
            &baseline,
            &mut saved,
            &mut draft,
            &mut applied,
            &mut reminders,
            &mut reminders_saved,
        );
        saved.content_dir = content_dir.clone();
        draft.content_dir = content_dir.clone();
        applied.content_dir = content_dir;
        *ui::config_draft(ui) = draft;
        *ui::reminders_draft(ui) = reminders;
        ui.selected_reminder = None;
        let changed = ui::update_store(state, |data| {
            data.config_saved = saved;
            data.config_applied = applied;
            data.reminders_saved = reminders_saved;
        })?;
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 导出配置文本并记到界面态。
    pub fn cfg_export(state: &mut AppState, ui: &mut UiState) -> SettingsView {
        ui::ensure(state, ui);
        let draft = ui::config_draft(ui).clone();
        let reminders = ui::reminders_draft(ui).clone();
        let (templates, today, board) = match state.store.data() {
            Some(data) => (
                data.templates.clone(),
                data.today.get("items").cloned().unwrap_or(Value::Null),
                data.board.clone(),
            ),
            None => (Value::Null, Value::Null, Value::Null),
        };
        match settings::export_text(&draft, &reminders, &templates, &today, &board) {
            Ok(text) => ui.export_text = text,
            Err(err) => eprintln!("[settings] 导出配置失败：{err}"),
        }
        ui::settings_view(state, ui)
    }

    /// 导入配置：给了文本就真正解析，否则按 Mock 的示例配置覆盖草稿。
    ///
    /// # Errors
    /// 文本不合法或包含非法取值时返回对应的领域错误，草稿保持不变。
    pub fn cfg_import(
        state: &mut AppState,
        ui: &mut UiState,
        text: Option<&str>,
    ) -> Result<SettingsView, DomainError> {
        ui::ensure(state, ui);
        // 导入的配置不携带界面外的文件夹选择：保留当前内容文件夹，避免把内容库挪回默认目录。
        let content_dir = ui::config_saved(state).content_dir;
        match text.filter(|text| !text.trim().is_empty()) {
            Some(text) => {
                let payload = settings::parse_import(text)?;
                *ui::config_draft(ui) = payload.config;
                *ui::reminders_draft(ui) = payload.reminders;
            }
            None => {
                *ui::config_draft(ui) = sample_config();
                if let Some(reminder) = ui
                    .reminders_draft
                    .get_or_insert_with(Vec::new)
                    .iter_mut()
                    .find(|reminder| reminder.id == "r1")
                {
                    reminder.advance = 120;
                }
            }
        }
        if let Some(draft) = ui.config_draft.as_mut() {
            draft.content_dir = content_dir;
        }
        Ok(ui::settings_view(state, ui))
    }

    /// 选择要复制的文本：参数为空时用最近一次导出的内容。
    pub fn export_copy(ui: &mut UiState, text: &str) -> String {
        if text.is_empty() {
            ui.export_text.clone()
        } else {
            text.to_string()
        }
    }

    /// 更新内容文件夹路径。
    pub fn set_library_dir(ui: &mut UiState, dir: &str) {
        ui.library_dir = dir.to_string();
    }

    /// 更换内容文件夹：写进三份设置副本并返回需要落盘的域。
    ///
    /// 内容库是扫描结果，换目录后由命令层触发重扫，因此这里只负责设置本身。
    ///
    /// # Errors
    /// 共享数据未初始化或版本冲突时返回 [`CommandError`]。
    pub fn set_content_dir(
        state: &mut AppState,
        ui: &mut UiState,
        dir: &str,
    ) -> Result<(SettingsView, Vec<String>), CommandError> {
        ui::ensure(state, ui);
        set_library_dir(ui, dir);
        *ui::config_draft(ui) = {
            let mut draft = ui::config_draft(ui).clone();
            draft.content_dir = dir.to_string();
            draft
        };
        let mut saved = ui::config_saved(state);
        saved.content_dir = dir.to_string();
        let mut applied = state
            .store
            .data()
            .map(|data| data.config_applied.clone())
            .unwrap_or_default();
        applied.content_dir = dir.to_string();
        let changed = ui::update_store(state, |data| {
            data.config_saved = saved;
            data.config_applied = applied;
        })?;
        Ok((ui::settings_view(state, ui), changed))
    }

    /// 更新检查的提示文案：固定「已是最新版本」，版本号与检查时刻。
    pub fn check_update() -> (String, String) {
        let now = chrono::Local::now().format("%H:%M");
        (
            "已是最新版本".to_string(),
            format!("简颉 {} · 检查于 今天 {now}", ui::APP_VERSION),
        )
    }

    /// 演示导入用的示例配置，逐项覆盖，与 Mock 的 `sampleConfig()` 一致。
    fn sample_config() -> AppConfig {
        AppConfig {
            lang: Lang::EnUs,
            theme_mode: ThemeMode::Dark,
            tray_style: TrayStyle::Mono,
            position: PopupPosition::Center,
            exit_method: ExitMethod::Esc,
            duration: 25,
            volume: 45,
            cue_volume: 45,
            pause_from: "23:00".into(),
            pause_to: "07:00".into(),
            snooze: vec![5, 10, 20],
            board_lines: 3,
            lock_hotkey: vec!["Ctrl".into(), "Shift".into(), "L".into()],
            pause_hotkey: vec!["Ctrl".into(), "Shift".into(), "P".into()],
            board_hotkey: vec!["Ctrl".into(), "Shift".into(), "B".into()],
            task_hotkey: vec!["Ctrl".into(), "Shift".into(), "T".into()],
            ..AppConfig::default()
        }
    }

    /// 重置用的基准提醒：一条锁屏、一条弹窗。
    fn baseline_reminders() -> Vec<Reminder> {
        vec![
            crate::domain::reminder::create("r1".into(), ReminderKind::Lock),
            crate::domain::reminder::create("r2".into(), ReminderKind::Popup),
        ]
    }

    /// 把分组行数写回看板域；看板还没播种时不凭空造结构。
    fn write_board_lines(board: &mut Value, lines: u8) {
        if let Some(object) = board.as_object_mut() {
            object.insert("lines".to_string(), Value::from(lines));
        }
    }

    /// 把设置键收窄成布尔开关。
    fn parse_flag(key: &str) -> Option<FlagKey> {
        match key {
            "autoStart" => Some(FlagKey::AutoStart),
            "pauseWindow" => Some(FlagKey::PauseWindow),
            "cueStart" => Some(FlagKey::CueStart),
            "cueEnd" => Some(FlagKey::CueEnd),
            _ => None,
        }
    }

    /// 把设置键收窄成热键项。
    fn parse_hotkey(key: &str) -> Option<HotkeyKey> {
        match key {
            "lockHotkey" => Some(HotkeyKey::Lock),
            "pauseHotkey" => Some(HotkeyKey::Pause),
            "boardHotkey" => Some(HotkeyKey::Board),
            "taskHotkey" => Some(HotkeyKey::Task),
            _ => None,
        }
    }

    /// 把取值命令的键与原始值收窄成一次取值写入。
    fn parse_setting(key: &str, raw: &Value) -> Option<SettingValue> {
        match key {
            "lang" => parse_enum(raw).map(SettingValue::Lang),
            "themeMode" => parse_enum(raw).map(SettingValue::ThemeMode),
            "trayStyle" => parse_enum(raw).map(SettingValue::TrayStyle),
            "position" => parse_enum(raw).map(SettingValue::Position),
            "exitMethod" => parse_enum(raw).map(SettingValue::ExitMethod),
            "pauseFrom" => raw.as_str().map(|text| SettingValue::PauseFrom(text.into())),
            "pauseTo" => raw.as_str().map(|text| SettingValue::PauseTo(text.into())),
            "duration" => raw.as_i64().map(SettingValue::Duration),
            "volume" => raw.as_i64().map(SettingValue::Volume),
            "cueVolume" => raw.as_i64().map(SettingValue::CueVolume),
            "videoId" => raw.as_str().map(|id| SettingValue::VideoId(id.into())),
            _ => None,
        }
    }

    /// 按 JSON 值反序列化枚举；取值非法时得到 `None`，与 Mock 的静默忽略一致。
    fn parse_enum<T: DeserializeOwned>(raw: &Value) -> Option<T> {
        serde_json::from_value(raw.clone()).ok()
    }
}

/// 广播设置视图。
pub fn publish(app: &AppHandle) {
    let manager = app.state::<Mutex<AppState>>();
    let view = {
        let guard = state::lock(&manager);
        let mut ui = ui::lock_ui();
        ui::settings_view(&guard, &mut ui)
    };
    engine::broadcast(app, events::SETTINGS_CHANGED, &view);
}

/// 执行一条设置规则：拿锁、改状态、释放锁、提交收尾。
fn run<T, F>(
    app: &AppHandle,
    state: &State<'_, Mutex<AppState>>,
    apply: F,
) -> Result<T, CommandError>
where
    F: FnOnce(&mut AppState, &mut UiState) -> Result<(T, Vec<String>), CommandError>,
{
    let (value, changed) = {
        let mut guard = state::lock(state);
        let mut ui = ui::lock_ui();
        apply(&mut guard, &mut ui)?
    };
    ui::finish(app, &changed)?;
    Ok(value)
}

/// 读取设置视图。
#[tauri::command]
pub fn settings_get(state: State<'_, Mutex<AppState>>) -> SettingsView {
    let guard = state::lock(&state);
    let mut ui = ui::lock_ui();
    rules::view(&guard, &mut ui)
}

/// 翻转一个布尔开关。
#[tauri::command]
pub fn settings_flag(
    key: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = run(&app, &state, |guard, ui| {
        Ok((rules::flag(guard, ui, &key), Vec::new()))
    })?;
    publish(&app);
    Ok(view)
}

/// 写入一个设置取值（保存后才生效的项）。
#[tauri::command]
pub fn settings_value(
    key: String,
    value: Value,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    write_value(&app, &state, &key, &value)
}

/// 写入一个设置取值（滑杆实时值）。
#[tauri::command]
pub fn settings_value_live(
    key: String,
    value: Value,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    write_value(&app, &state, &key, &value)
}

/// 写入一个设置取值（分段按钮点选）。
#[tauri::command]
pub fn settings_value_press(
    key: String,
    value: Value,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    write_value(&app, &state, &key, &value)
}

/// 写入提示音开关。
#[tauri::command]
pub fn settings_value_flag(
    key: String,
    value: Option<bool>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = run(&app, &state, |guard, ui| {
        Ok((rules::value_flag(guard, ui, &key, value), Vec::new()))
    })?;
    publish(&app);
    Ok(view)
}

/// 开始录入一组热键：只提示，不改设置。
#[tauri::command]
pub fn settings_hotkey(
    key: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let (view, known) = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::hotkey_begin(&mut guard, &mut ui, &key)
    };
    if known {
        ui::toast(
            &app,
            ToastKind::Ok,
            "请按下新的组合键",
            "Esc 取消录入。",
        );
    }
    publish(&app);
    Ok(view)
}

/// 写入一组新热键。
#[tauri::command]
pub fn settings_hotkey_set(
    key: String,
    parts: Vec<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let outcome = rules::hotkey_set(&mut state::lock(&state), &mut ui::lock_ui(), &key, &parts);
    match outcome {
        Ok(view) => {
            ui::toast(
                &app,
                ToastKind::Ok,
                "热键已更新",
                parts.join(" + "),
            );
            publish(&app);
            Ok(view)
        }
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "需要组合键", err.message.clone());
            publish(&app);
            Err(err.into())
        }
    }
}

/// 取消热键录入。
#[tauri::command]
pub fn settings_hotkey_cancel(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = rules::view(&state::lock(&state), &mut ui::lock_ui());
    publish(&app);
    Ok(view)
}

/// 检查更新：固定返回「已是最新版本」。
#[tauri::command]
pub fn settings_check_update(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = rules::view(&state::lock(&state), &mut ui::lock_ui());
    let (title, body) = rules::check_update();
    ui::toast(&app, ToastKind::Ok, title, body);
    publish(&app);
    Ok(view)
}

/// 试听提示音：按草稿的开关与提醒音量播放开始音或结束音。
#[tauri::command]
pub fn settings_cue_play(
    kind: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let cue = match kind.as_deref() {
        Some("end") => CueKind::End,
        _ => CueKind::Start,
    };
    let view = rules::cue_play(
        &mut state::lock(&state),
        &mut ui::lock_ui(),
        cue,
        &media::SystemAudio,
    );
    publish(&app);
    Ok(view)
}

/// 暂停 / 恢复全部提醒。
#[tauri::command]
pub fn settings_pause_toggle(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::pause_toggle(&mut guard, &mut ui)
    };
    engine::sync_views(&app);
    publish(&app);
    Ok(view)
}

/// 添加一个稍后选项。
#[tauri::command]
pub fn settings_snooze_add(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    match rules::snooze_add(&mut state::lock(&state), &mut ui::lock_ui()) {
        Ok(view) => {
            publish(&app);
            Ok(view)
        }
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "最多 6 个选项", err.message.clone());
            publish(&app);
            Err(err.into())
        }
    }
}

/// 删除一个稍后选项。
#[tauri::command]
pub fn settings_snooze_del(
    index: i64,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let outcome = rules::snooze_del(
        &mut state::lock(&state),
        &mut ui::lock_ui(),
        clamp_index(index),
    );
    match outcome {
        Ok(view) => {
            publish(&app);
            Ok(view)
        }
        Err(err) if err.code == "snooze-last" => {
            ui::toast(
                &app,
                ToastKind::Warn,
                "至少保留一个选项",
                "可以改成更小的分钟数。",
            );
            publish(&app);
            Err(err.into())
        }
        Err(err) => {
            publish(&app);
            Err(err.into())
        }
    }
}

/// 改写一个稍后选项的分钟数。
#[tauri::command]
pub fn settings_snooze_set(
    index: i64,
    value: i64,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let outcome = rules::snooze_set(
        &mut state::lock(&state),
        &mut ui::lock_ui(),
        clamp_index(index),
        value,
    );
    if outcome.is_err() {
        publish(&app);
    }
    let view = outcome?;
    publish(&app);
    Ok(view)
}

/// 恢复默认稍后选项。
#[tauri::command]
pub fn settings_snooze_reset(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = rules::snooze_reset(&mut state::lock(&state), &mut ui::lock_ui());
    ui::toast(&app, ToastKind::Ok, "已恢复默认", "1 / 3 / 5 / 10 / 15 分钟");
    publish(&app);
    Ok(view)
}

/// 更换内容文件夹：打开系统选择文件夹窗口，选完写进设置并触发重扫。
#[tauri::command]
pub fn settings_lib_path(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = rules::view(&state::lock(&state), &mut ui::lock_ui());
    let handle = app.clone();
    app.dialog().file().pick_folder(move |folder| {
        let Some(path) = folder.and_then(|path| path.simplified().into_path().ok()) else {
            return;
        };
        let dir = path.display().to_string();
        let changed = {
            let manager = handle.state::<Mutex<AppState>>();
            let mut guard = state::lock(&manager);
            let mut ui = ui::lock_ui();
            match rules::set_content_dir(&mut guard, &mut ui, &dir) {
                Ok((_, changed)) => changed,
                Err(err) => {
                    eprintln!("[settings] 写入内容文件夹失败：{}", err.message);
                    publish(&handle);
                    return;
                }
            }
        };
        if let Err(err) = ui::finish(&handle, &changed) {
            eprintln!("[settings] 内容文件夹落盘失败：{}", err.message);
        }
        publish(&handle);
        crate::app::library_scan::spawn(&handle);
    });
    Ok(view)
}

/// 导出配置文本。
#[tauri::command]
pub fn settings_cfg_export(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::cfg_export(&mut guard, &mut ui)
    };
    publish(&app);
    Ok(view)
}

/// 导入配置：给了 `text` 就解析文本，否则按示例配置覆盖草稿。
#[tauri::command]
pub fn settings_cfg_import(
    text: Option<String>,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let outcome = rules::cfg_import(
        &mut state::lock(&state),
        &mut ui::lock_ui(),
        text.as_deref(),
    );
    let view = match outcome {
        Ok(view) => view,
        Err(err) => {
            ui::toast(&app, ToastKind::Warn, "配置无法导入", err.message.clone());
            publish(&app);
            return Err(err.into());
        }
    };
    reminder_cmd::publish(&app);
    ui::toast(
        &app,
        ToastKind::Ok,
        "配置已导入",
        "示例配置已覆盖当前设置，保存后生效。",
    );
    publish(&app);
    Ok(view)
}

/// 重置全部配置。
#[tauri::command]
pub fn settings_cfg_reset(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let (view, changed) = {
        let mut guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        rules::reset(&mut guard, &mut ui)?
    };
    ui::finish(&app, &changed)?;
    reminder_cmd::publish(&app);
    ui::toast(
        &app,
        ToastKind::Ok,
        "已重置",
        "设置与提醒已恢复默认，看板、今日清单与内容库标题保留。",
    );
    publish(&app);
    Ok(view)
}

/// 保存设置。
#[tauri::command]
pub fn settings_save(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = run(&app, &state, rules::save)?;
    reminder_cmd::publish(&app);
    ui::toast(
        &app,
        ToastKind::Ok,
        "设置已保存",
        "提醒引擎将按新配置重新计时。",
    );
    publish(&app);
    Ok(view)
}

/// 应用设置。
#[tauri::command]
pub fn settings_apply(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = run(&app, &state, rules::apply)?;
    ui::toast(&app, ToastKind::Ok, "已应用", "窗口关闭后配置仍然生效。");
    publish(&app);
    Ok(view)
}

/// 取消未保存改动。
#[tauri::command]
pub fn settings_cancel(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let view = run(&app, &state, rules::cancel)?;
    reminder_cmd::publish(&app);
    ui::toast(&app, ToastKind::Ok, "已还原修改", "回到上次保存的配置。");
    publish(&app);
    Ok(view)
}

/// 复制配置文本到剪贴板。
#[tauri::command]
pub fn settings_export_copy(
    text: String,
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<SettingsView, CommandError> {
    let (view, copy) = {
        let guard = state::lock(&state);
        let mut ui = ui::lock_ui();
        let copy = rules::export_copy(&mut ui, &text);
        (ui::settings_view(&guard, &mut ui), copy)
    };
    if ui::write_clipboard(&copy) {
        ui::toast(&app, ToastKind::Ok, "已复制", "内容已写入剪贴板。");
    } else {
        ui::toast(
            &app,
            ToastKind::Warn,
            "请手动复制",
            "按 Ctrl+C 复制即可。",
        );
    }
    publish(&app);
    Ok(view)
}

/// 三个取值命令的共同实现。
fn write_value(
    app: &AppHandle,
    state: &State<'_, Mutex<AppState>>,
    key: &str,
    value: &Value,
) -> Result<SettingsView, CommandError> {
    let outcome = run(app, state, |guard, ui| rules::value(guard, ui, key, value));
    match outcome {
        Ok(view) => {
            publish(app);
            Ok(view)
        }
        Err(err) if err.code == "invalid-time" => {
            ui::toast(
                app,
                ToastKind::Warn,
                "请填完整的暂停时段",
                "格式为 HH:MM，例如 22:00。",
            );
            publish(app);
            let guard = state::lock(state);
            Ok(rules::view(&guard, &mut ui::lock_ui()))
        }
        Err(err) => {
            publish(app);
            Err(err)
        }
    }
}

/// 把界面传来的下标收窄成 `usize`；负数按下标越界处理。
fn clamp_index(index: i64) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}
