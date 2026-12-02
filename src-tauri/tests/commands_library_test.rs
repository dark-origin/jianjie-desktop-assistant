//! P3 内容库命令的集成测试：每条命令至少一条冒烟用例。

mod commands_support;

use commands_support as support;
use jianjie_desktop_assistant_lib::app::commands::library_cmd::rules;
use jianjie_desktop_assistant_lib::domain::model::{LibraryKind, SessionKind};
use jianjie_desktop_assistant_lib::domain::pick::RANDOM_CONTENT;

#[test]
fn library_get_returns_video_tab() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::view(&state, &mut ui, LibraryKind::Video);
    assert_eq!(view.kind, LibraryKind::Video);
    assert_eq!(view.items.len(), 2);
    assert_eq!(view.selected_id, "v1");
    assert_eq!(view.default_video_title, "茶歇 · 呼吸练习");
    assert_eq!(view.count_text, "2 条内容");
    let detail = view.detail.unwrap();
    assert_eq!(detail.bind_label, "已用于锁屏");
    assert!(!detail.can_bind);
}

#[test]
fn lib_search_filters_by_title_and_resets_selection() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::search(&state, &mut ui, LibraryKind::Video, "绿", false);
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].id, "v2");
    assert_eq!(view.query, "绿");
    let view = rules::search(&state, &mut ui, LibraryKind::Video, "", true);
    assert_eq!(view.query, "");
    assert_eq!(view.selected_id, "v1");
}

#[test]
fn lib_import_filter_matches_tab_kind() {
    let (name, video_exts) = rules::import_filter(LibraryKind::Video);
    assert_eq!(name, "视频文件");
    assert!(video_exts.contains(&"mp4"));
    assert!(video_exts.contains(&"webm"));
    let (name, image_exts) = rules::import_filter(LibraryKind::Image);
    assert_eq!(name, "图片文件");
    assert!(image_exts.contains(&"jpg"));
    assert!(image_exts.contains(&"png"));
}

#[test]
fn lib_rename_updates_id_title_and_migrates_default_video() {
    let mut state = support::state();
    let mut ui = support::ui();
    // 测试环境没有真实文件，把内容目录指向临时目录并放一个对应文件。
    let dir = std::env::temp_dir().join(format!("jianjie-lib-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("v1.mp4");
    std::fs::write(&old, b"x").unwrap();

    let (view, changed, old_path, new_path) =
        rules::rename(&mut state, &mut ui, "v1", "  新名字  ", Some(old.clone())).unwrap();
    assert!(changed.contains(&"library".to_string()));
    assert_eq!(view.kind, LibraryKind::Video);
    assert_eq!(old_path.unwrap(), old);
    assert_eq!(new_path.unwrap(), dir.join("新名字.mp4"));
    let lib = &state.store.data().unwrap().library;
    assert!(
        lib.items
            .iter()
            .any(|item| item.id == "新名字" && item.title == "新名字")
    );
    assert_eq!(
        lib.default_video_id.as_deref(),
        Some("新名字"),
        "默认视频 id 应随重命名迁移"
    );
    assert_eq!(
        rules::rename(&mut state, &mut ui, "missing", "x", None)
            .unwrap_err()
            .code,
        "library-not-found"
    );
    assert_eq!(
        rules::rename(&mut state, &mut ui, "新名字", "   ", None)
            .unwrap_err()
            .code,
        "title-empty"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lib_select_switches_tab_by_item_kind() {
    let state = support::state();
    let mut ui = support::ui();
    let view = rules::select(&state, &mut ui, "b1", LibraryKind::Video);
    assert_eq!(view.kind, LibraryKind::Image);
    assert_eq!(view.selected_id, "b1");
    let view = rules::select(&state, &mut ui, "missing", LibraryKind::Video);
    assert_eq!(view.kind, LibraryKind::Video);
}

#[test]
fn lib_preview_builds_lock_request() {
    let state = support::state();
    let (kind, request) = rules::preview_request(&state, "v1").unwrap();
    assert_eq!(kind, LibraryKind::Video);
    assert_eq!(request.kind, SessionKind::Lock);
    assert_eq!(request.item_id.as_deref(), Some("v1"));
    assert!(rules::preview_request(&state, "missing").is_none());
}

#[test]
fn lib_bind_syncs_library_and_three_config_copies() {
    let mut state = support::state();
    let mut ui = support::ui();
    let (view, changed) = rules::bind(&mut state, &mut ui, "v2").unwrap();
    assert_eq!(view.default_video_id.as_deref(), Some("v2"));
    assert!(changed.contains(&"library".to_string()));
    assert!(changed.contains(&"settings".to_string()));
    let data = state.store.data().unwrap();
    assert_eq!(data.library.default_video_id.as_deref(), Some("v2"));
    assert_eq!(data.config_saved.video_id, "v2");
    assert_eq!(data.config_applied.video_id, "v2");
    assert_eq!(ui.config_draft.as_ref().unwrap().video_id, "v2");
    assert_eq!(
        rules::bind(&mut state, &mut ui, "b1").unwrap_err().code,
        "not-a-video"
    );
}

#[test]
fn lib_delete_rebinds_default_and_resets_reminder_content() {
    let mut state = support::state();
    let mut ui = support::ui();
    let (view, changed) = rules::delete(&mut state, &mut ui, "v1").unwrap();
    assert_eq!(view.kind, LibraryKind::Video);
    assert!(changed.contains(&"library".to_string()));
    let data = state.store.data().unwrap();
    assert_eq!(data.library.default_video_id.as_deref(), Some("v2"));
    assert_eq!(data.config_saved.video_id, "v2");
    assert_eq!(data.reminders_saved[0].content_video, RANDOM_CONTENT);
    let draft = ui.reminders_draft.as_ref().unwrap();
    assert_eq!(draft[0].content_video, RANDOM_CONTENT);
    assert_eq!(
        rules::delete(&mut state, &mut ui, "v1").unwrap_err().code,
        "library-not-found"
    );
}

#[test]
fn lib_field_rewrites_title_and_rejects_empty() {
    let mut state = support::state();
    let mut ui = support::ui();
    rules::select(&state, &mut ui, "v2", LibraryKind::Video);
    let (view, empty, changed) =
        rules::field(&mut state, &mut ui, "v2", "title", "  新标题  ").unwrap();
    assert!(!empty);
    assert!(changed.contains(&"library".to_string()));
    assert_eq!(view.detail.unwrap().title, "新标题");
    assert_eq!(state.store.data().unwrap().library.items[1].title, "新标题");
    let (view, empty, _) = rules::field(&mut state, &mut ui, "v2", "title", "   ").unwrap();
    assert!(empty);
    assert_eq!(view.detail.unwrap().title, "新标题");
}
