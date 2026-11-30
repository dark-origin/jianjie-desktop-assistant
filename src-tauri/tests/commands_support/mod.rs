//! 命令层集成测试共用的样例共享数据。
//!
//! 直接构造六个共享域并调用 `SharedStore::init`，不依赖磁盘与 Tauri 运行时；
//! 每个用例拿到的都是独立 `AppState` 与 `UiState`，互不干扰。

use jianjie_desktop_assistant_lib::app::commands::ui::UiState;
use jianjie_desktop_assistant_lib::app::state::AppState;
use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Library, LibraryItem, LibraryKind, Reminder, ReminderKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::reminder;
use serde_json::json;

/// 一条视频。
pub fn video(id: &str, title: &str) -> LibraryItem {
    LibraryItem {
        id: id.to_string(),
        kind: LibraryKind::Video,
        title: title.to_string(),
        cover: format!("/assets/{id}.jpg"),
        src: String::new(),
        duration: 240,
        tip: String::new(),
        alt: String::new(),
    }
}

/// 一张背景图。
pub fn image(id: &str, title: &str) -> LibraryItem {
    LibraryItem {
        id: id.to_string(),
        kind: LibraryKind::Image,
        title: title.to_string(),
        cover: format!("/assets/{id}.jpg"),
        src: format!("/assets/{id}.jpg"),
        duration: 0,
        tip: String::new(),
        alt: String::new(),
    }
}

/// 两条提醒：r1 锁屏型指定了默认视频 v1，r2 弹窗型。
pub fn reminders() -> Vec<Reminder> {
    let mut lock = reminder::create("r1".into(), ReminderKind::Lock);
    lock.content_video = "v1".into();
    vec![lock, reminder::create("r2".into(), ReminderKind::Popup)]
}

/// 一份六个域齐全的样例数据。
pub fn shared_data() -> SharedData {
    SharedData {
        config_saved: AppConfig::default(),
        config_applied: AppConfig::default(),
        reminders_saved: reminders(),
        library: Library {
            items: vec![
                video("v1", "茶歇 · 呼吸练习"),
                video("v2", "绿植"),
                image("b1", "森林"),
                image("b2", "海岸"),
            ],
            default_video_id: Some("v1".into()),
        },
        templates: json!([{ "id": "tpl-1", "name": "深度工作" }]),
        board: json!({ "lanes": [], "lines": 2, "laneWidth": 360 }),
        today: json!({ "items": [{ "id": "t-1", "title": "写周报" }] }),
    }
}

/// 已初始化共享数据的运行时状态。
pub fn state() -> AppState {
    let mut state = AppState::default();
    state.store.init(shared_data());
    state
}

/// 全新的界面态。
pub fn ui() -> UiState {
    UiState::default()
}
