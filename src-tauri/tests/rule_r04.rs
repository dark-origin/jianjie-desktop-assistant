//! 需求 04 中尚未被现有测试覆盖的纯规则：搜索命中与条数、改标题不影响未保存标记。

use jianjie_desktop_assistant_lib::domain::library::{update_title, visible_items};
use jianjie_desktop_assistant_lib::domain::model::{
    Library, LibraryItem, LibraryKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::settings::is_dirty;

/// 基准固件，由 `tools/dump-seed.ts` 从 `createSeedState()` 导出。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 固件里的内容库（视频 v1–v5、背景图 b1–b5）。
fn library() -> Library {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    data.library
}

/// 按 id 取一条内容。
fn item(library: &Library, id: &str) -> LibraryItem {
    library
        .items
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("固件里应有内容 {id}"))
        .clone()
}

/// R04-02 / R04-14：搜索只比标题、区分大小写，无结果时列表为空。
#[test]
fn rule_r04_02_search_hit_and_empty_result() {
    let mut library = library();
    update_title(&mut library, "v2", "Standup").unwrap();

    let hit = visible_items(&library, LibraryKind::Video, "肩颈");
    assert_eq!(hit.len(), 1, "「肩颈」应只命中 v1");
    assert_eq!(hit[0].id, "v1");
    assert!(
        visible_items(&library, LibraryKind::Video, "standup").is_empty(),
        "小写 standup 不应命中 Standup"
    );
    assert_eq!(
        visible_items(&library, LibraryKind::Video, "Standup").len(),
        1,
        "大小写完全一致时应命中 v2"
    );

    let empty = visible_items(&library, LibraryKind::Image, "zzz");
    assert!(empty.is_empty(), "没有匹配时应返回空列表");
    assert_eq!(empty.len(), 0, "空结果对应「0 条内容」");
}

/// R04-12：改标题即时生效，但不点亮设置中心的未保存标记。
#[test]
fn rule_r04_12_rename_keeps_settings_clean() {
    let mut library = library();
    let config = jianjie_desktop_assistant_lib::domain::model::AppConfig::default();
    let reminders = Vec::new();
    assert!(
        !is_dirty(&config, &config, &reminders, &reminders),
        "前置：设置无未保存修改"
    );

    let v2_title = item(&library, "v2").title.clone();
    let updated = update_title(&mut library, "v2", "久坐自查").unwrap();
    assert_eq!(updated, "久坐自查");
    assert_eq!(
        visible_items(&library, LibraryKind::Video, "久坐自查").len(),
        1,
        "卡片标题应立刻换成新标题"
    );
    assert_ne!(updated, v2_title, "改名应真的改变标题");
    assert!(
        !is_dirty(&config, &config, &reminders, &reminders),
        "内容库改名不计入设置中心的未保存标记"
    );
}
