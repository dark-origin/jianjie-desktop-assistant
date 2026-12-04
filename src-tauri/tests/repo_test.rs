//! repo 层的落盘行为：备份、损坏恢复、缺文件、原子写，YAML 文件名，以及共享域的完整往返。
//!
//! 内容库来自内容目录扫描、不落盘，因此往返用例只覆盖设置、提醒、模板、看板与今日。
//!
//! 直接操盘的用例在 `CARGO_TARGET_TMPDIR` 下的独立目录做真实读写；
//! 共享域入口 `SharedStore` 自己取 `<root>/config`，用例用 `JIANJIE_HOME`
//! 把根目录重定向到临时目录，并用一把锁串行（环境变量进程级共享）。跑完不残留。

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use jianjie_desktop_assistant_lib::app::store::{DOMAINS, SharedStore};
use jianjie_desktop_assistant_lib::domain::error::CODE_STORAGE;
use jianjie_desktop_assistant_lib::domain::model::{AppConfig, Library, SharedData};
use jianjie_desktop_assistant_lib::domain::seed;
use jianjie_desktop_assistant_lib::repo::{
    self, board_repo, config_repo, paths, reminder_repo, sqlite_task_repo,
};
use serde_json::{Value, json};

/// 串行访问 `JIANJIE_HOME` 的锁；环境变量进程级共享，并行会互相覆盖。
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// 为每个用例准备独立目录：同一用例重复运行时先清空。
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("repo-test")
        .join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("清理旧测试目录");
    }
    fs::create_dir_all(&dir).expect("建立测试目录");
    dir
}

/// 用例结束时清掉 `JIANJIE_HOME`，避免断言失败后污染后续用例。
struct HomeEnvGuard;

impl Drop for HomeEnvGuard {
    fn drop(&mut self) {
        // SAFETY: edition 2024 的 `remove_var` 是 unsafe；调用方持有 `ENV_LOCK`，
        // 用例进程里没有其他线程并发读写环境变量。
        unsafe { std::env::remove_var(paths::ROOT_ENV) };
    }
}

/// 把 `JIANJIE_HOME` 指到新的临时目录后执行用例，返回用例结果。
fn with_home<T>(name: &str, run: impl FnOnce(PathBuf) -> T) -> T {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    let home = temp_dir(name).join("nested/home");
    // SAFETY: 同上，已在 `ENV_LOCK` 内串行设置，且没有其他线程读取该变量。
    unsafe { std::env::set_var(paths::ROOT_ENV, &home) };
    let _guard = HomeEnvGuard;
    run(home)
}

/// 一份六个域都非空的样例数据。
fn sample_data() -> SharedData {
    SharedData {
        config_saved: AppConfig::default(),
        config_applied: AppConfig::default(),
        reminders_saved: Vec::new(),
        library: Library {
            items: Vec::new(),
            default_video_id: Some("v1".into()),
        },
        templates: json!([{ "id": "tpl-1", "name": "深度工作", "items": [] }]),
        board: json!({ "lanes": [], "laneWidth": 320 }),
        today: json!({ "items": [{ "id": "task-1", "title": "写周报", "level": 1, "done": false, "createdAt": 100 }] }),
    }
}

#[test]
fn write_keeps_previous_file_as_backup() {
    let dir = temp_dir("backup");
    let path = dir.join("value.yml");

    repo::write_yaml_with_backup(&path, &json!({ "n": 1 })).expect("首次写入");
    assert!(
        !dir.join("value.yml.bak").exists(),
        "首次落盘没有旧文件，不应产生备份"
    );

    repo::write_yaml_with_backup(&path, &json!({ "n": 2 })).expect("第二次写入");
    let main: Value = repo::read_yaml(&path).expect("读正式文件").expect("应存在");
    let backup: Value = repo::read_yaml(&dir.join("value.yml.bak"))
        .expect("读备份")
        .expect("应存在");

    assert_eq!(main, json!({ "n": 2 }));
    assert_eq!(backup, json!({ "n": 1 }), "备份应是上一次的完整内容");
}

#[test]
fn corrupt_file_recovers_from_backup() {
    let dir = temp_dir("recover");
    let path = dir.join("value.yml");

    repo::write_yaml_with_backup(&path, &json!({ "v": 1 })).expect("首次写入");
    repo::write_yaml_with_backup(&path, &json!({ "v": 2 })).expect("第二次写入");
    fs::write(&path, "v: [1, 2").expect("写坏正式文件");

    let value: Value = repo::read_yaml_with_recovery(&path)
        .expect("应能从备份恢复")
        .expect("应恢复出内容");

    assert_eq!(value, json!({ "v": 1 }), "应恢复为备份中的上一版数据");
}

#[test]
fn corrupt_file_without_backup_returns_error_with_path() {
    let dir = temp_dir("corrupt");
    let path = dir.join("value.yml");
    fs::write(&path, "v: [1, 2").expect("写坏正式文件");

    let err = repo::read_yaml_with_recovery::<Value>(&path).expect_err("无备份时应报错");

    assert_eq!(err.code, CODE_STORAGE);
    assert_eq!(err.file_path(), Some(path.as_path()));
    assert!(
        err.message.contains("YAML 解析失败"),
        "错误消息应说明解析失败，实际为：{}",
        err.message
    );
}

#[test]
fn missing_file_reads_as_none() {
    let dir = temp_dir("missing");

    assert!(
        repo::read_yaml::<Value>(&dir.join("absent.yml"))
            .expect("缺文件不是错误")
            .is_none()
    );
    with_home("missing-store", |_| {
        assert!(
            SharedStore::load_from().expect("缺文件不是错误").is_none(),
            "没有完整存档时应返回 None，由后端播种",
        );
    });
}

#[test]
fn interrupted_write_keeps_old_content() {
    let dir = temp_dir("atomic");
    let path = dir.join("value.yml");
    let tmp = dir.join("value.yml.tmp");

    repo::write_yaml(&path, &json!({ "v": 1 })).expect("首次写入");
    // 模拟上次写入在改名之前被打断，只留下半截临时文件。
    fs::write(&tmp, "v: [半截").expect("写入临时文件");

    let value: Value = repo::read_yaml(&path).expect("读正式文件").expect("应存在");
    assert_eq!(value, json!({ "v": 1 }), "正式文件应保持上一次的完整内容");

    repo::write_yaml(&path, &json!({ "v": 2 })).expect("再次写入");
    assert!(!tmp.exists(), "改名成功后临时文件不应残留");
    assert_eq!(
        repo::read_yaml::<Value>(&path).expect("读正式文件"),
        Some(json!({ "v": 2 }))
    );
}

#[test]
fn save_domains_writes_yaml_json_and_sqlite_then_reloads() {
    let data = sample_data();
    with_home("roundtrip", |home| {
        let config_dir = home.join("config");
        let mut store = SharedStore::default();
        store.init(data.clone());
        let domains: Vec<String> = DOMAINS.iter().map(|name| (*name).to_string()).collect();
        store.save_domains(&domains).expect("六域落盘");
        assert!(config_dir.join(config_repo::FILE_NAME).is_file());
        assert!(!config_dir.join(reminder_repo::FILE_NAME).exists());
        assert!(!config_dir.join("reminders.yml.bak").exists());
        assert!(config_dir.join(board_repo::FILE_NAME).is_file());
        assert!(config_dir.join(sqlite_task_repo::FILE_NAME).is_file());
        assert!(!config_dir.join("today.yml").exists());
        assert!(!config_dir.join("templates.yml").exists());
        let loaded = SharedStore::load_from()
            .expect("应能读回")
            .expect("存档存在");
        assert_eq!(loaded.reminders_saved, data.reminders_saved);
        assert_eq!(loaded.today, data.today);
        assert_eq!(loaded.templates, data.templates);
        assert!(loaded.library.items.is_empty());
        assert_eq!(loaded.board.get("laneWidth"), data.board.get("laneWidth"));
    });
}
#[test]
fn save_domains_skips_unchanged_domains() {
    with_home("partial", |home| {
        let config_dir = home.join("config");
        let mut store = SharedStore::default();
        let data = sample_data();
        store.init(data.clone());
        store
            .save_domains(&["board".to_string()])
            .expect("只写看板");
        assert!(config_dir.join(board_repo::FILE_NAME).is_file());
        assert!(!config_dir.join(sqlite_task_repo::FILE_NAME).exists());
        assert!(!config_dir.join(config_repo::FILE_NAME).exists());
        assert!(!config_dir.join(reminder_repo::FILE_NAME).exists());
        let board = board_repo::load(&config_dir).unwrap().unwrap();
        assert_eq!(board.get("lanes"), data.board.get("lanes"));
        assert_eq!(board.get("laneWidth"), data.board.get("laneWidth"));
        assert!(!home.join("data/jianjie.db").exists());
    });
}
#[test]
fn legacy_todo_yml_is_not_read_as_compatibility_storage() {
    with_home("legacy-todo", |home| {
        let config_dir = home.join("config");
        config_repo::save(&config_dir, &AppConfig::default(), &AppConfig::default()).unwrap();
        sqlite_task_repo::initialize(&config_dir).unwrap();
        sqlite_task_repo::save_reminders(&config_dir, &[]).unwrap();
        fs::write(
            config_dir.join("todo.yml"),
            "board: { lanes: [{ id: old }] }
today: { items: [{ id: old }] }
",
        )
        .unwrap();
        let loaded = SharedStore::load_from().unwrap().unwrap();
        assert_eq!(loaded.board["lanes"], json!([]));
        assert_eq!(loaded.today, json!({"items":[]}));
        assert!(config_dir.join("todo.yml").exists(), "本次不清理todo.yml");
    });
}
#[test]
fn save_domains_today_only_keeps_board() {
    with_home("today-only", |home| {
        let config_dir = home.join("config");
        let mut store = SharedStore::default();
        let data = sample_data();
        store.init(data.clone());
        store
            .save_domains(&["today".to_string()])
            .expect("只写今日任务");
        assert!(config_dir.join(sqlite_task_repo::FILE_NAME).is_file());
        assert!(!config_dir.join(board_repo::FILE_NAME).exists());
        let (today, _) = sqlite_task_repo::load(&config_dir).unwrap();
        assert_eq!(today, data.today);
    });
}
#[test]
fn load_from_keeps_board_and_initializes_empty_sqlite_task_data() {
    with_home("fill-missing-side", |home| {
        let config_dir = home.join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let data = sample_data();
        config_repo::save(&config_dir, &data.config_saved, &data.config_applied).unwrap();
        sqlite_task_repo::initialize(&config_dir).unwrap();
        sqlite_task_repo::save_reminders(&config_dir, &data.reminders_saved).unwrap();
        board_repo::save(&config_dir, &json!({"lanes":[{"id":"l1","name":"甲","color":"#07C160","tasks":[],"mode":"card","folded":false}],"laneWidth":320,"hideDone":false})).unwrap();
        let loaded = SharedStore::load_from().unwrap().unwrap();
        assert_eq!(loaded.board["lanes"][0]["name"], "甲");
        assert_eq!(loaded.today, json!({"items":[]}));
        assert_eq!(loaded.templates, json!([]));
        assert!(config_dir.join(sqlite_task_repo::FILE_NAME).is_file());
    });
}
#[test]
fn load_from_initializes_empty_board_and_sqlite_task_data() {
    with_home("fill-both-missing", |home| {
        let config_dir = home.join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let data = sample_data();
        config_repo::save(&config_dir, &data.config_saved, &data.config_applied).unwrap();
        sqlite_task_repo::initialize(&config_dir).unwrap();
        sqlite_task_repo::save_reminders(&config_dir, &data.reminders_saved).unwrap();
        let loaded = SharedStore::load_from().unwrap().unwrap();
        assert_eq!(loaded.board["lanes"], json!([]));
        assert_eq!(loaded.today, json!({"items":[]}));
        assert_eq!(loaded.templates, json!([]));
        assert!(config_dir.join(board_repo::FILE_NAME).is_file());
        assert!(config_dir.join(sqlite_task_repo::FILE_NAME).is_file());
    });
}
#[test]
fn config_file_round_trips_as_settings_yml() {
    let dir = temp_dir("config-roundtrip");
    let config = AppConfig::default();

    config_repo::save(&dir, &config, &config).expect("写 settings.yml");

    let path = dir.join("settings.yml");
    assert!(path.is_file(), "应写成 settings.yml");
    let text = fs::read_to_string(&path).expect("读 settings.yml");
    assert!(
        text.contains("configSaved:"),
        "YAML 键应保持 camelCase，实际为：{text}"
    );
    assert!(
        !text.contains("remindersSaved:"),
        "提醒已移到 reminders.yml，settings.yml 不应再含提醒，实际为：{text}"
    );

    let loaded = config_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded.config_saved, config);
    assert_eq!(loaded.config_applied, config);
}

#[test]
fn reminders_migrate_from_yaml_to_sqlite_and_cleanup_legacy_files() {
    let dir = temp_dir("reminders-migrate");
    let reminders = seed::shared().reminders_saved;
    assert!(!reminders.is_empty(), "种子应提供 r1–r5 提醒");
    reminder_repo::save(&dir, &reminders).expect("准备旧提醒YAML");
    fs::copy(dir.join("reminders.yml"), dir.join("reminders.yml.bak")).unwrap();

    sqlite_task_repo::initialize(&dir).expect("初始化数据库");
    let loaded = sqlite_task_repo::load_reminders(&dir).expect("迁移并读回提醒");

    assert_eq!(loaded, reminders, "提醒字段与定时时间应完整迁移");
    assert!(!dir.join("reminders.yml").exists());
    assert!(!dir.join("reminders.yml.bak").exists());
    let reopened = sqlite_task_repo::load_reminders(&dir).expect("重启后从SQLite读取");
    assert_eq!(reopened, reminders, "迁移标记应避免重复导入");
}

#[test]
fn reminders_sqlite_round_trip_preserves_noise_selection_semantics() {
    let dir = temp_dir("reminders-noise");
    let mut reminders = seed::shared().reminders_saved;
    reminders[0].noise_enabled = true;
    reminders[0].noise_id = "noise-1".into();
    reminders[1].noise_enabled = true;
    reminders[1].noise_id = "random-noise".into();
    sqlite_task_repo::initialize(&dir).unwrap();
    sqlite_task_repo::save_reminders(&dir, &reminders).unwrap();
    assert_eq!(sqlite_task_repo::load_reminders(&dir).unwrap(), reminders);
}

#[test]
fn invalid_legacy_reminder_keeps_yaml_files_for_recovery() {
    let dir = temp_dir("reminders-invalid");
    let mut reminders = seed::shared().reminders_saved;
    reminders[0].gap = 1;
    reminder_repo::save(&dir, &reminders).unwrap();
    fs::copy(dir.join("reminders.yml"), dir.join("reminders.yml.bak")).unwrap();
    sqlite_task_repo::initialize(&dir).unwrap();

    assert!(sqlite_task_repo::load_reminders(&dir).is_err());
    assert!(dir.join("reminders.yml").is_file());
    assert!(dir.join("reminders.yml.bak").is_file());
}

#[test]
fn board_file_round_trips_as_board_json() {
    let dir = temp_dir("board-roundtrip");
    // 字符串里装数字与布尔值时，落盘再读回必须仍是字符串，不能被 JSON 解析改写。
    let board = json!({
        "lanes": [{
            "id": "lane-1",
            "tasks": [{ "title": "100", "due": "2026-11-20", "flag": "true" }],
        }],
        "laneWidth": 320,
    });

    board_repo::save(&dir, &board).expect("写 board.json");
    assert!(dir.join("board.json").is_file(), "应写成 board.json");

    // 落盘文件是「一级分类 → 二级分组」的嵌套结构，且未分类分组的 id 固定。
    let text = fs::read_to_string(dir.join("board.json")).expect("读 board.json");
    let file: Value = serde_json::from_str(&text).expect("应是合法 JSON");
    assert_eq!(file["version"], 2, "新版结构带版本号");
    let groups = file["categories"][0]["groups"]
        .as_array()
        .expect("分类下应有二级分组");
    assert_eq!(groups[0]["id"], "lane-1", "分组落在二级位置");
    assert_eq!(file["categories"][0]["id"], "uncategorized");

    let loaded = board_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    let task = &loaded["lanes"][0]["tasks"][0];
    assert_eq!(task["title"], "100", "数字样字符串应原样保留");
    assert_eq!(task["due"], "2026-11-20", "日期字符串应原样保留");
    assert_eq!(task["flag"], "true", "布尔样字符串应原样保留");
    assert!(task["title"].is_string(), "title 应仍是字符串");
    assert!(task["flag"].is_string(), "flag 应仍是字符串");
    assert_eq!(loaded["laneWidth"], 320, "宽度应原样保留");
    assert!(
        loaded["lanes"][0].get("row").is_none(),
        "旧版行号字段不应再出现"
    );
}

/// 旧版 `board.yml` 存在时应迁移成 `board.json`，且分类归属保留。
#[test]
fn legacy_board_yml_migrates_to_nested_json() {
    let dir = temp_dir("board-migrate");
    fs::write(
        dir.join("board.yml"),
        "lanes:\n  - id: l1\n    name: 甲\n    tasks:\n      - id: i1\n        title: 任务\ntasks: []\ncategories:\n  - id: c1\n    name: 工作\n    color: '#576B95'\nassignments:\n  - laneId: l1\n    categoryId: c1\nlaneWidth: 400\n",
    )
    .expect("写旧版 board.yml");

    let loaded = board_repo::load(&dir)
        .expect("应能读回")
        .expect("旧文件应被读到");
    assert_eq!(loaded["lanes"][0]["id"], "l1", "分组应保留");
    assert_eq!(loaded["categories"][0]["id"], "c1", "分类应保留");
    assert_eq!(loaded["assignments"][0]["categoryId"], "c1", "归属应保留");
    assert!(
        dir.join("board.json").is_file(),
        "迁移后应立即写出 board.json"
    );
    let text = fs::read_to_string(dir.join("board.json")).expect("读 board.json");
    assert!(!text.contains("lineWidth"), "文件应是合法 JSON");
    let file: Value = serde_json::from_str(&text).expect("应是合法 JSON");
    assert_eq!(file["categories"][0]["groups"][0]["id"], "l1");
}

/// 迁移时从旧任务 id 回填创建/完成时间；解析不出时间的任务保持不写。
#[test]
fn legacy_board_migration_backfills_task_times() {
    let dir = temp_dir("board-backfill");
    fs::write(
        dir.join("board.yml"),
        "lanes:\n  - id: l1\n    name: 甲\n    tasks:\n      - id: i17963055858940\n        title: 新建任务\n        done: false\n      - id: i17963055858941\n        title: 已完成任务\n        done: true\n      - id: t1\n        title: 无时间任务\n        done: false\n",
    )
    .expect("写旧版 board.yml");

    let loaded = board_repo::load(&dir)
        .expect("应能读回")
        .expect("旧文件应被读到");
    let tasks = loaded["lanes"][0]["tasks"]
        .as_array()
        .expect("应有任务列表");
    assert_eq!(tasks[0]["createdAt"], 1_796_305_585_894_i64);
    assert!(
        tasks[0].get("completedAt").is_none(),
        "未完成任务没有完成时间"
    );
    assert_eq!(tasks[1]["completedAt"], 1_796_305_585_894_i64);
    assert!(
        tasks[2].get("createdAt").is_none(),
        "解析不出时间的任务不写字段"
    );
}

#[test]
fn today_tasks_round_trip_through_sqlite() {
    let dir = temp_dir("today-roundtrip");
    let today = json!({"items":[
        {"id":"root","title":"根任务","level":1,"done":false,"createdAt":100,"priority":"high"},
        {"id":"child","title":"子任务","level":2,"done":true,"createdAt":101,"completedAt":102,"due":"tomorrow"},
        {"id":"sibling","title":"同级任务","level":1,"done":false,"createdAt":103}
    ]});
    sqlite_task_repo::initialize(&dir).unwrap();
    sqlite_task_repo::save(&dir, Some(&today), None).unwrap();
    assert_eq!(sqlite_task_repo::load(&dir).unwrap().0, today);
}
#[test]
fn templates_round_trip_through_sqlite() {
    let dir = temp_dir("templates-roundtrip");
    let templates = json!([{"id":"tpl-1","name":"工作日","items":[
        {"id":"task-1","title":"准备","level":1,"done":true,"createdAt":123,"completedAt":456},
        {"id":"task-2","title":"检查","level":2,"done":false,"createdAt":124,"tag":"work"}
    ]}]);
    sqlite_task_repo::initialize(&dir).unwrap();
    sqlite_task_repo::save(&dir, None, Some(&templates)).unwrap();
    assert_eq!(sqlite_task_repo::load(&dir).unwrap().1, templates);
}
