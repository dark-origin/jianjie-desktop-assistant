//! 白噪音规则的集成测试。
//!
//! 覆盖 `domain::noise` 的纯规则、`noise.yml` 的写读往返，以及会话视图对提醒
//! 白噪音配置的透传；只驱动纯状态机，不启动 Tauri 外壳。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jianjie_desktop_assistant_lib::app::noise_store::{load_at, save_at};
use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, Library, NoiseLibrary, PreviewRequest, Reminder, ReminderCardView, SessionForm,
    SessionKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::noise::{
    ALLOWED_EXT, MAX_NOISE_BYTES, delete, import_item, sanitize, set_default,
};
use jianjie_desktop_assistant_lib::domain::scheduler::FirePlan;
use jianjie_desktop_assistant_lib::domain::session::Session;
use jianjie_desktop_assistant_lib::repo::{read_yaml, write_yaml};

/// 基准固件，由 `tools/dump-seed.ts` 从 `createSeedState()` 导出。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 固定起点：2026-11-25 12:00:00 的毫秒时间戳。
const NOW: i64 = 1_795_588_800_000;

/// 读入固件并取出已生效设置、全部提醒与内容库。
fn seed() -> (AppConfig, Vec<Reminder>, Library) {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    (data.config_applied, data.reminders_saved, data.library)
}

/// 取固件里的 r1 提醒并改写它的白噪音配置。
fn reminder_with_noise(enabled: bool, noise_id: &str) -> Reminder {
    let (_, reminders, _) = seed();
    let mut found = reminders
        .into_iter()
        .find(|entry| entry.id == "r1")
        .expect("固件里应有 r1");
    found.noise_enabled = enabled;
    found.noise_id = noise_id.to_string();
    found
}

/// 用预览入口打开一张卡片，返回渲染用的卡片数据。
fn open_card(kind: SessionKind, reminder: Reminder) -> ReminderCardView {
    let (config, reminders, library) = seed();
    let request = PreviewRequest {
        kind,
        form: Some(SessionForm::Corner),
        reminder: Some(reminder),
        reminder_id: None,
        item_id: None,
    };
    let mut session = Session::default();
    session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览卡片应能打开");
    session.view(false).card.expect("预览必须有卡片数据")
}

/// 默认库：三条内置声源，默认项为白噪音。
#[test]
fn rule_noise_default_library_has_three_builtins() {
    let lib = NoiseLibrary::default();

    let ids: Vec<&str> = lib.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(
        ids,
        ["builtin-white", "builtin-pink", "builtin-rain"],
        "内置声源应有固定三条"
    );
    let names: Vec<&str> = lib.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["白噪音", "粉红噪音", "雨声"], "内置名称应固定");
    assert_eq!(lib.default_id, "builtin-white", "默认声源应为白噪音");
    for item in &lib.items {
        assert!(item.src.is_empty(), "内置声源不应有文件地址");
        assert_eq!(item.size, 0, "内置声源不应有文件大小");
        assert!(item.builtin.is_some(), "内置声源应标记种类");
    }
    assert_eq!(ALLOWED_EXT, ["mp3", "wav", "ogg", "m4a", "flac"]);
}

/// 扩展名不在白名单内时拒绝导入。
#[test]
fn rule_noise_import_rejects_unknown_extension() {
    let lib = NoiseLibrary::default();
    let err = import_item(&lib, "rain.txt", String::new(), 1024).expect_err("非法扩展名应被拒绝");

    assert_eq!(err.code, "extension", "错误码应为 extension");
    assert!(!err.ok, "命令错误必须是失败形状");
}

/// 超过 20MB 的文件拒绝导入，恰好 20MB 可以通过。
#[test]
fn rule_noise_import_rejects_oversized_file() {
    let lib = NoiseLibrary::default();

    let err = import_item(&lib, "rain.mp3", String::new(), MAX_NOISE_BYTES + 1)
        .expect_err("超过 20MB 应被拒绝");
    assert_eq!(err.code, "too-large", "错误码应为 too-large");

    let ok =
        import_item(&lib, "rain.mp3", String::new(), MAX_NOISE_BYTES).expect("恰好 20MB 应通过");
    assert_eq!(ok.size, MAX_NOISE_BYTES, "应保留文件大小");
}

/// 重名时追加计数后缀，id 从现有最大编号加一。
#[test]
fn rule_noise_import_dedupes_names_and_increments_ids() {
    let mut lib = NoiseLibrary::default();

    let first = import_item(&lib, "雨声.mp3", "a".into(), 10).expect("首次导入应成功");
    assert_eq!(first.name, "雨声 (2)", "与内置重名时应追加计数后缀");
    assert_eq!(first.id, "noise-1", "首个导入 id 应为 noise-1");
    lib.items.push(first);

    let second = import_item(&lib, "雨声.mp3", "b".into(), 10).expect("再次导入应成功");
    assert_eq!(second.name, "雨声 (3)", "再次重名应继续递增后缀");
    assert_eq!(second.id, "noise-2", "id 应在最大编号上加一");
    lib.items.push(second);

    let third = import_item(&lib, "rain.flac", "c".into(), 10).expect("第三次导入应成功");
    assert_eq!(third.name, "rain", "不重名时沿用文件主名");
    assert_eq!(third.id, "noise-3", "id 应继续递增");
    assert!(third.builtin.is_none(), "导入的声源不是内置声源");
}

/// 删除默认项时回落到剩余第一条，删空后默认 id 置空串。
#[test]
fn rule_noise_delete_default_falls_back() {
    let mut lib = NoiseLibrary::default();
    let item = import_item(&lib, "rain.mp3", "rain-src".into(), 10).expect("导入应成功");
    lib.items.push(item);
    lib.default_id = "noise-1".into();

    let removed = delete(&mut lib, "noise-1").expect("删除导入声源应成功");
    assert_eq!(removed.as_deref(), Some("rain-src"), "应返回被删声源地址");
    assert_eq!(lib.default_id, "builtin-white", "默认项应回落到第一条");

    let item = import_item(&lib, "wind.wav", "wind-src".into(), 10).expect("导入应成功");
    let second_id = item.id.clone();
    lib.items.push(item);
    lib.default_id = second_id.clone();
    delete(&mut lib, &second_id).expect("删除最后一个导入声源应成功");
    assert_eq!(lib.default_id, "builtin-white", "剩余内置项时回落到第一条");
}

/// 只有一条声源时删掉它，默认 id 置空串。
#[test]
fn rule_noise_delete_last_item_clears_default() {
    let mut lib = NoiseLibrary {
        items: Vec::new(),
        default_id: String::new(),
    };
    let item = import_item(&lib, "rain.mp3", "src".into(), 10).expect("导入应成功");
    lib.items.push(item);
    lib.default_id = "noise-1".into();

    delete(&mut lib, "noise-1").expect("删除应成功");
    assert!(lib.items.is_empty(), "列表应被清空");
    assert_eq!(lib.default_id, "", "剩余为空时默认 id 应为空串");
}

/// 内置声源不能删除。
#[test]
fn rule_noise_delete_builtin_rejected() {
    let mut lib = NoiseLibrary::default();
    let err = delete(&mut lib, "builtin-pink").expect_err("内置声源应被拒绝");

    assert_eq!(err.code, "builtin", "错误码应为 builtin");
    assert_eq!(err.message, "内置声源不能删除。", "错误消息应与契约一致");
    assert_eq!(lib.items.len(), 3, "失败时列表不应变化");
}

/// 删除不存在的声源返回 not-found。
#[test]
fn rule_noise_delete_missing_rejected() {
    let mut lib = NoiseLibrary::default();
    let err = delete(&mut lib, "noise-99").expect_err("不存在的声源应被拒绝");

    assert_eq!(err.code, "not-found", "错误码应为 not-found");
}

/// 设置默认项：存在时成功，不存在返回 not-found。
#[test]
fn rule_noise_set_default_checks_existence() {
    let mut lib = NoiseLibrary::default();

    set_default(&mut lib, "builtin-rain").expect("内置声源可设为默认");
    assert_eq!(lib.default_id, "builtin-rain", "默认项应被更新");

    let err = set_default(&mut lib, "noise-99").expect_err("不存在的声源应被拒绝");
    assert_eq!(err.code, "not-found", "错误码应为 not-found");
    assert_eq!(lib.default_id, "builtin-rain", "失败时默认项不应变化");
}

/// noise.yml 写读往返：字段名按 camelCase 落盘，读回后完全相等。
#[test]
fn rule_noise_library_round_trips_through_yaml_file() {
    let dir = unique_temp_dir();
    std::fs::create_dir_all(&dir).expect("应能创建临时目录");
    let path = dir.join("noise.yml");

    let lib = NoiseLibrary {
        items: {
            let mut items = NoiseLibrary::default().items;
            items.push(
                import_item(
                    &NoiseLibrary::default(),
                    "rain.mp3",
                    "noise/noise-1.mp3".into(),
                    42,
                )
                .expect("导入应成功"),
            );
            items
        },
        default_id: "noise-1".into(),
    };
    write_yaml(&path, &lib).expect("写入应成功");

    let text = std::fs::read_to_string(&path).expect("应能读回文件");
    assert!(text.contains("defaultId:"), "落盘字段名应为 camelCase");
    assert!(text.contains("builtin:"), "内置种类应落盘");

    let restored: NoiseLibrary = read_yaml(&path).expect("读取应成功").expect("文件应存在");
    assert_eq!(restored, lib, "读回内容应与写入一致");
    assert_eq!(
        restored.items.last().map(|item| item.src.as_str()),
        Some("noise/noise-1.mp3"),
        "音频地址应随库落盘"
    );

    std::fs::remove_dir_all(&dir).expect("应能清理临时目录");
}

/// 生成进程内唯一的临时目录，避免并行测试互相覆盖。
fn unique_temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("系统时间应晚于 1970")
        .as_nanos();
    std::env::temp_dir().join(format!("jianjie-noise-{}-{nanos}", std::process::id()))
}

/// 清理库时丢弃越界音频地址、修正无效默认项，空库默认 id 置空串。
#[test]
fn rule_noise_sanitize_drops_outside_src_and_fixes_default() {
    let allowed = unique_temp_dir().join("noise");
    let inside = allowed.join("noise-1.mp3").to_string_lossy().into_owned();
    let outside = unique_temp_dir()
        .join("escape.mp3")
        .to_string_lossy()
        .into_owned();
    let traversal = allowed
        .join("..")
        .join("escape.mp3")
        .to_string_lossy()
        .into_owned();

    let mut lib = NoiseLibrary::default();
    let kept = import_item(&lib, "keep.mp3", inside, 10).expect("导入应成功");
    lib.items.push(kept);
    let mut escaped = import_item(&lib, "escape.mp3", outside, 10).expect("导入应成功");
    escaped.id = "noise-2".into();
    lib.items.push(escaped);
    let mut sneaky = import_item(&lib, "sneaky.mp3", traversal, 10).expect("导入应成功");
    sneaky.id = "noise-3".into();
    lib.items.push(sneaky);
    lib.default_id = "noise-2".into();

    sanitize(&mut lib, &allowed);

    let ids: Vec<&str> = lib.items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(
        ids,
        ["builtin-white", "builtin-pink", "builtin-rain", "noise-1"],
        "越界地址与 `..` 绕行的条目都应被移除"
    );
    assert_eq!(lib.default_id, "builtin-white", "无效默认应回落到第一条");

    let mut empty = NoiseLibrary {
        items: Vec::new(),
        default_id: "noise-9".into(),
    };
    sanitize(&mut empty, &allowed);
    assert!(empty.items.is_empty(), "空库清理后仍应为空");
    assert_eq!(empty.default_id, "", "空库默认 id 应为空串");
}

/// 连续导入同名文件三次：名称依次加计数后缀，id 互不重复。
#[test]
fn rule_noise_import_names_and_ids_stay_unique() {
    let mut lib = NoiseLibrary {
        items: Vec::new(),
        default_id: String::new(),
    };
    let mut names = Vec::new();
    for _ in 0..3 {
        let item = import_item(&lib, "名字.mp3", "src".into(), 10).expect("导入应成功");
        names.push(item.name.clone());
        lib.items.push(item);
    }

    assert_eq!(
        names,
        ["名字", "名字 (2)", "名字 (3)"],
        "同名连续导入应按顺序追加计数后缀"
    );
    let mut ids: Vec<String> = lib.items.iter().map(|item| item.id.clone()).collect();
    assert_eq!(ids, ["noise-1", "noise-2", "noise-3"], "id 应连续递增");
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3, "三次导入的 id 必须互不重复");
}

/// 覆盖写入生成备份；主文件损坏时能从备份恢复。
#[test]
fn rule_noise_backup_recovers_corrupt_file() {
    let dir = unique_temp_dir();
    std::fs::create_dir_all(&dir).expect("应能创建临时目录");
    let path = dir.join("noise.yml");
    let backup = dir.join("noise.yml.bak");

    let mut lib = NoiseLibrary::default();
    let src = dir.join("noise-1.mp3").to_string_lossy().into_owned();
    let item = import_item(&lib, "rain.mp3", src, 42).expect("导入应成功");
    lib.items.push(item);
    lib.default_id = "noise-1".into();

    save_at(&path, &lib).expect("首次写入应成功");
    assert!(!backup.exists(), "首次写入没有旧文件，不应生成备份");
    save_at(&path, &lib).expect("第二次写入应成功");
    assert!(backup.exists(), "覆盖写入前应生成 .bak 备份");

    std::fs::write(&path, "items: [坏掉的 YAML").expect("应能写坏主文件");
    let restored = load_at(&path, &dir);
    assert_eq!(restored, lib, "主文件损坏时应从备份恢复出原库");

    std::fs::remove_dir_all(&dir).expect("应能清理临时目录");
}

/// 提醒开启白噪音后，正式锁屏的视图带上同样的声源配置。
#[test]
fn rule_noise_lock_view_carries_reminder_noise() {
    let (config, _, library) = seed();

    let on = reminder_with_noise(true, "builtin-rain");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &on, &config, &library, &mut last_bg, NOW);
    let lock = session.view(false).lock.expect("正式锁屏必须带锁屏数据");
    assert!(lock.noise_enabled, "提醒开启白噪音时锁屏应播放白噪音");
    assert_eq!(lock.noise_id, "builtin-rain", "锁屏应透传提醒选的声源");

    let off = reminder_with_noise(false, "default");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &off, &config, &library, &mut last_bg, NOW);
    let lock = session.view(false).lock.expect("正式锁屏必须带锁屏数据");
    assert!(!lock.noise_enabled, "提醒关闭白噪音时锁屏不应播放");
}

/// 弹窗卡与预提醒卡都透传提醒的白噪音配置。
#[test]
fn rule_noise_popup_card_carries_reminder_noise() {
    let popup = open_card(
        SessionKind::Popup,
        reminder_with_noise(true, "builtin-rain"),
    );
    assert!(popup.noise_enabled, "弹窗卡应透传白噪音开关");
    assert_eq!(popup.noise_id, "builtin-rain", "弹窗卡应透传声源 id");

    let prelock = open_card(
        SessionKind::Prelock,
        reminder_with_noise(true, "builtin-rain"),
    );
    assert!(prelock.noise_enabled, "预提醒卡应透传白噪音开关");
    assert_eq!(prelock.noise_id, "builtin-rain", "预提醒卡应透传声源 id");
}
