//! 内容库域规则（`domain::library`）的集成测试。
//!
//! 用例从模块内嵌单测原样迁出，测试逻辑与断言未改动，只把 `use super::*`
//! 换成对 `jianjie_desktop_assistant_lib::domain` 的显式引用。

use jianjie_desktop_assistant_lib::domain::library::{
    backgrounds, bind_video, choose_background, default_video, delete, find, import,
    random_background, update_title, visible_items,
};
use jianjie_desktop_assistant_lib::domain::model::{
    Library, LibraryItem, LibraryKind, Reminder, ReminderKind,
};
use jianjie_desktop_assistant_lib::domain::pick::RANDOM_CONTENT;
use jianjie_desktop_assistant_lib::domain::reminder;

fn video(id: &str, title: &str) -> LibraryItem {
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

fn image(id: &str, title: &str) -> LibraryItem {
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

fn sample_library() -> Library {
    Library {
        items: vec![
            video("v1", "茶歇 · 呼吸练习"),
            video("v2", "绿植"),
            image("b1", "森林"),
            image("b2", "海岸"),
        ],
        default_video_id: Some("v1".to_string()),
    }
}

fn reminder_with(id: &str, kind: ReminderKind) -> Reminder {
    reminder::create(id.to_string(), kind)
}

#[test]
fn visible_items_filters_kind_and_title() {
    let library = sample_library();
    let videos = visible_items(&library, LibraryKind::Video, "");
    assert_eq!(videos.len(), 2);
    let hit = visible_items(&library, LibraryKind::Video, "茶歇");
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0].id, "v1");
    assert!(visible_items(&library, LibraryKind::Video, "森林").is_empty());
    assert!(visible_items(&library, LibraryKind::Image, "森").len() == 1);
}

#[test]
fn search_is_case_sensitive() {
    let mut library = sample_library();
    library.items.push(video("v3", "Tea Break"));
    assert_eq!(visible_items(&library, LibraryKind::Video, "Tea").len(), 1);
    assert!(visible_items(&library, LibraryKind::Video, "tea").is_empty());
}

#[test]
fn default_video_requires_video_kind() {
    let mut library = sample_library();
    assert_eq!(default_video(&library).unwrap().id, "v1");
    library.default_video_id = Some("b1".to_string());
    assert!(default_video(&library).is_none());
    library.default_video_id = None;
    assert!(default_video(&library).is_none());
}

#[test]
fn bind_video_rejects_images_and_missing_items() {
    let mut library = sample_library();
    assert_eq!(bind_video(&mut library, "v2").unwrap(), "v2");
    assert_eq!(library.default_video_id.as_deref(), Some("v2"));
    assert_eq!(
        bind_video(&mut library, "b1").unwrap_err().code,
        "not-a-video"
    );
    assert_eq!(
        bind_video(&mut library, "nope").unwrap_err().code,
        "library-not-found"
    );
}

#[test]
fn deleting_default_video_rebinds_first_remaining() {
    let mut library = sample_library();
    let mut reminders = vec![
        reminder_with("r1", ReminderKind::Lock),
        reminder_with("r2", ReminderKind::Popup),
    ];
    reminders[0].content_video = "v1".to_string();
    reminders[1].content_video = "v2".to_string();

    let outcome = delete(&mut library, &mut reminders, "v1").unwrap();
    assert_eq!(outcome.kind, LibraryKind::Video);
    assert!(outcome.removed_default_video);
    assert_eq!(outcome.new_default_video.as_deref(), Some("v2"));
    assert_eq!(library.default_video_id.as_deref(), Some("v2"));
    assert_eq!(outcome.reset_reminder_ids, vec!["r1".to_string()]);
    assert_eq!(reminders[0].content_video, RANDOM_CONTENT);
    assert_eq!(reminders[1].content_video, "v2");
}

#[test]
fn deleting_non_default_video_keeps_binding() {
    let mut library = sample_library();
    let mut reminders = Vec::new();
    let outcome = delete(&mut library, &mut reminders, "v2").unwrap();
    assert!(!outcome.removed_default_video);
    assert_eq!(library.default_video_id.as_deref(), Some("v1"));
    assert!(reminders.is_empty());
}

#[test]
fn deleting_last_video_clears_default() {
    let mut library = Library {
        items: vec![video("v1", "唯一")],
        default_video_id: Some("v1".to_string()),
    };
    let outcome = delete(&mut library, &mut [], "v1").unwrap();
    assert!(outcome.removed_default_video);
    assert!(outcome.new_default_video.is_none());
    assert!(library.default_video_id.is_none());
}

#[test]
fn deleting_image_cascades_to_background_choice() {
    let mut library = sample_library();
    let mut reminders = vec![reminder_with("r1", ReminderKind::Popup)];
    reminders[0].content_bg = "b2".to_string();

    let outcome = delete(&mut library, &mut reminders, "b2").unwrap();
    assert_eq!(outcome.kind, LibraryKind::Image);
    assert!(!outcome.removed_default_video);
    assert_eq!(outcome.reset_reminder_ids, vec!["r1".to_string()]);
    assert_eq!(reminders[0].content_bg, RANDOM_CONTENT);
}

#[test]
fn deleting_missing_item_reports_not_found() {
    let mut library = sample_library();
    assert_eq!(
        delete(&mut library, &mut [], "nope").unwrap_err().code,
        "library-not-found"
    );
}

#[test]
fn update_title_trims_and_rejects_empty() {
    let mut library = sample_library();
    let title = update_title(&mut library, "v1", "  新的标题  ").unwrap();
    assert_eq!(title, "新的标题");
    assert_eq!(find(&library, "v1").unwrap().title, "新的标题");
    assert_eq!(
        update_title(&mut library, "v1", "   ").unwrap_err().code,
        "title-empty"
    );
    let long = "字".repeat(200);
    assert_eq!(
        update_title(&mut library, "v1", &long)
            .unwrap()
            .chars()
            .count(),
        200
    );
}

#[test]
fn import_validates_and_inserts_first() {
    let mut library = sample_library();
    let mut item = video("v9", "  新导入的视频  ");
    let id = import(&mut library, item.clone()).unwrap();
    assert_eq!(id, "v9");
    assert_eq!(library.items[0].id, "v9");
    assert_eq!(library.items[0].title, "新导入的视频");

    assert_eq!(
        import(&mut library, item.clone()).unwrap_err().code,
        "duplicate-id"
    );

    item.id = "v10".into();
    item.title = "  ".into();
    assert_eq!(import(&mut library, item).unwrap_err().code, "title-empty");

    let mut broken_video = video("v11", "零时长");
    broken_video.duration = 0;
    assert_eq!(
        import(&mut library, broken_video).unwrap_err().code,
        "invalid-import"
    );

    let mut broken_image = image("b9", "无地址");
    broken_image.src.clear();
    assert_eq!(
        import(&mut library, broken_image).unwrap_err().code,
        "invalid-import"
    );
}

#[test]
fn background_pick_never_repeats_last() {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    let library = sample_library();
    let images = backgrounds(&library);
    assert_eq!(images.len(), 2);
    let mut rng = StdRng::seed_from_u64(7);
    let mut last: Option<String> = None;
    for _ in 0..64 {
        let picked = choose_background(&images, last.as_deref(), &mut rng).unwrap();
        if let Some(previous) = &last {
            assert_ne!(&picked.id, previous);
        }
        last = Some(picked.id.clone());
    }
}

#[test]
fn single_background_is_returned_even_if_last() {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    let library = Library {
        items: vec![image("b1", "唯一")],
        default_video_id: None,
    };
    let images = backgrounds(&library);
    let mut rng = StdRng::seed_from_u64(1);
    let picked = choose_background(&images, Some("b1"), &mut rng).unwrap();
    assert_eq!(picked.id, "b1");
    assert!(random_background(&library, Some("b1")).is_some());
    assert!(
        random_background(
            &Library {
                items: vec![],
                default_video_id: None
            },
            None
        )
        .is_none()
    );
}
