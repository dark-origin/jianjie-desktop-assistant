//! repo 层的落盘行为：备份、损坏恢复、缺文件、原子写，YAML 文件名，以及共享域的完整往返。
//!
//! 内容库来自内容目录扫描、不落盘，因此往返用例只覆盖设置、提醒、模板、看板与今日。
//!
//! 直接操盘的用例在 `CARGO_TARGET_TMPDIR` 下的独立目录做真实读写；
//! 共享域入口 `SharedStore` 自己取 `<root>/config`，用例用 `JIANJIE_HOME`
//! 把根目录重定向到临时目录，并用一把锁串行（环境变量进程级共享）。跑完不残留。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use jianjie_desktop_assistant_lib::app::store::{DOMAINS, SharedStore};
use jianjie_desktop_assistant_lib::domain::error::CODE_STORAGE;
use jianjie_desktop_assistant_lib::domain::model::{AppConfig, Library, SharedData};
use jianjie_desktop_assistant_lib::domain::seed;
use jianjie_desktop_assistant_lib::repo::{
    self, board_repo, config_repo, paths, reminder_repo, task_repo, today_repo,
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
    let _lock = ENV_LOCK.lock().expect("环境变量锁被污染");
    let home = temp_dir(name).join("nested/home");
    // SAFETY: 同上，已在 `ENV_LOCK` 内串行设置，且没有其他线程读取该变量。
    unsafe { std::env::set_var(paths::ROOT_ENV, &home) };
    let _guard = HomeEnvGuard;
    run(home)
}

/// 旧版 SQLite 存档已废弃：`data/` 下不应再出现任何 `.db` 文件。
fn has_legacy_db_file(home: &Path) -> bool {
    let Ok(entries) = fs::read_dir(home.join("data")) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .path()
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("db"))
    })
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
        templates: json!([{ "id": "tpl-1", "name": "深度工作" }]),
        board: json!({ "lanes": [], "laneWidth": 320 }),
        today: json!({ "items": [{ "id": "task-1", "title": "写周报" }] }),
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
fn save_domains_writes_yaml_files_and_reloads() {
    let data = sample_data();
    with_home("roundtrip", |home| {
        let config_dir = home.join("config");
        let mut store = SharedStore::default();
        let (_, written) = store.init(data.clone());
        assert!(written, "首次初始化应写入");

        let domains: Vec<String> = DOMAINS.iter().map(|name| (*name).to_string()).collect();
        store.save_domains(&domains).expect("六域落盘");

        for file_name in [
            config_repo::FILE_NAME,
            reminder_repo::FILE_NAME,
            today_repo::FILE_NAME,
            task_repo::TEMPLATES_FILE,
        ] {
            assert!(
                config_dir.join(file_name).is_file(),
                "{file_name} 应出现在配置目录"
            );
            assert!(file_name.ends_with(".yml"), "{file_name} 应是 YAML 文件名");
        }
        assert!(
            config_dir.join(board_repo::FILE_NAME).is_file(),
            "看板应写成 board.json"
        );

        assert!(!has_legacy_db_file(&home), "看板与今日清单不再落 SQLite");
        assert!(
            !config_dir.join("library.yml").exists(),
            "内容库来自目录扫描，不应产生 library.yml"
        );
        assert!(
            !config_dir.join("todo.yml").exists(),
            "看板与今日清单分文件存放，不应再写 todo.yml"
        );
        let loaded = SharedStore::load_from()
            .expect("应能读回")
            .expect("存档齐全时应返回数据");
        assert!(
            loaded.library.items.is_empty(),
            "内容库不落盘，读回的应是空库"
        );
        // 内容库是内存态，落盘往返只比对设置、提醒、模板、看板与今日。
        let mut expected = data.clone();
        expected.library.items.clear();
        expected.library.default_video_id = None;
        // 看板现在走嵌套 JSON（一级分类 → 二级分组），读回会补上版本内的默认字段；
        // 其余域逐字比对，看板只比对内容本身。
        assert_eq!(loaded.board.get("lanes"), expected.board.get("lanes"));
        assert_eq!(
            loaded.board.get("laneWidth"),
            expected.board.get("laneWidth")
        );
        expected.board = loaded.board.clone();
        assert_eq!(loaded, expected, "落盘再读回应与内存数据一致");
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

        assert!(
            config_dir.join(board_repo::FILE_NAME).is_file(),
            "只写看板应写出 board.json"
        );
        assert!(
            !config_dir.join(today_repo::FILE_NAME).exists(),
            "今日清单未变化不应写出 today.yml"
        );
        assert!(
            !config_dir.join(config_repo::FILE_NAME).exists(),
            "设置未变化不应写出 settings.yml"
        );
        assert!(
            !config_dir.join(reminder_repo::FILE_NAME).exists(),
            "提醒未变化不应写出 reminders.yml"
        );
        assert!(
            !config_dir.join(task_repo::TEMPLATES_FILE).exists(),
            "模板未变化不应写出 templates.yml"
        );
        assert!(!has_legacy_db_file(&home), "不应留下旧版 SQLite 存档");

        let board = board_repo::load(&config_dir)
            .expect("应能读回 board.json")
            .expect("文件应存在");
        assert_eq!(
            board.get("lanes"),
            data.board.get("lanes"),
            "board.json 应含当前看板分组"
        );
        assert_eq!(
            board.get("laneWidth"),
            data.board.get("laneWidth"),
            "看板宽度应原样读回"
        );
    });
}

#[test]
fn legacy_todo_yml_is_read_until_split_files_exist() {
    with_home("legacy-todo", |home| {
        let config_dir = home.join("config");
        // 先全量落盘生成其余配置文件，再删掉拆分后的两份新文件、
        // 换成旧版合并存档：看板与今日清单同在一份 todo.yml。
        let mut store = SharedStore::default();
        let data = sample_data();
        store.init(data.clone());
        let domains: Vec<String> = DOMAINS.iter().map(|name| (*name).to_string()).collect();
        store.save_domains(&domains).expect("全量落盘");
        fs::remove_file(config_dir.join(board_repo::FILE_NAME)).expect("删 board.json");
        fs::remove_file(config_dir.join(today_repo::FILE_NAME)).expect("删 today.yml");
        fs::write(
            config_dir.join("todo.yml"),
            "board:\n  lanes: []\ntoday:\n  items:\n    - id: task-1\n      title: 写周报\n",
        )
        .expect("写旧版 todo.yml");

        let loaded = SharedStore::load_from()
            .expect("应能读回")
            .expect("旧存档存在时应返回数据");
        assert_eq!(
            loaded.board.get("lanes"),
            Some(&json!([])),
            "看板应来自旧 todo.yml"
        );
        assert_eq!(
            loaded.today,
            json!({ "items": [{ "id": "task-1", "title": "写周报" }] }),
            "今日清单应来自旧 todo.yml"
        );

        // 落盘后新文件成为唯一事实源，旧文件不再被读。
        let mut store = SharedStore::default();
        store.init(loaded);
        store
            .save_domains(&["board".to_string(), "today".to_string()])
            .expect("落盘拆分后的两份文件");
        assert!(config_dir.join(board_repo::FILE_NAME).is_file());
        assert!(config_dir.join(today_repo::FILE_NAME).is_file());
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
            .expect("只写今日清单");

        assert!(
            config_dir.join(today_repo::FILE_NAME).is_file(),
            "只写今日应写出 today.yml"
        );
        assert!(
            !config_dir.join(board_repo::FILE_NAME).exists(),
            "看板未变化不应写出 board.yml"
        );
        let today = today_repo::load(&config_dir)
            .expect("应能读回 today.yml")
            .expect("文件应存在");
        let memory = store.data().expect("已初始化");
        assert_eq!(today, memory.today, "今日清单应与内存一致");
    });
}

#[test]
fn load_from_fills_missing_side_with_empty_data() {
    with_home("fill-missing-side", |home| {
        let config_dir = home.join("config");
        fs::create_dir_all(&config_dir).expect("建配置目录");
        // 只写看板，today.yml 缺失：以前整份存档报错，现在应补空。
        let data = sample_data();
        config_repo::save(&config_dir, &data.config_saved, &data.config_applied)
            .expect("写 settings.yml");
        reminder_repo::save(&config_dir, &data.reminders_saved).expect("写 reminders.yml");
        task_repo::save_templates(&config_dir, &data.templates).expect("写 templates.yml");
        board_repo::save(
            &config_dir,
            &json!({ "lanes": [{ "id": "l1", "name": "甲", "color": "#07C160", "tasks": [], "mode": "card", "folded": false }], "laneWidth": 320, "hideDone": false }),
        )
        .expect("写 board.json");

        let loaded = SharedStore::load_from()
            .expect("单边缺失不应报错")
            .expect("应恢复出数据");
        assert_eq!(loaded.board["lanes"][0]["name"], "甲", "已有看板应原样读回");
        assert_eq!(loaded.today["items"], json!([]), "缺失的今日清单应补空");
        assert!(
            config_dir.join(today_repo::FILE_NAME).is_file(),
            "补齐的今日清单应立即落盘"
        );
    });
}

#[test]
fn load_from_fills_both_missing_with_empty_files() {
    with_home("fill-both-missing", |home| {
        let config_dir = home.join("config");
        fs::create_dir_all(&config_dir).expect("建配置目录");
        // 其它四个文件在、board.yml 与 today.yml 都不在：不再报 storage 错。
        let data = sample_data();
        config_repo::save(&config_dir, &data.config_saved, &data.config_applied)
            .expect("写 settings.yml");
        reminder_repo::save(&config_dir, &data.reminders_saved).expect("写 reminders.yml");
        task_repo::save_templates(&config_dir, &data.templates).expect("写 templates.yml");

        let loaded = SharedStore::load_from()
            .expect("两侧缺失不应报错")
            .expect("应恢复出数据");
        assert_eq!(loaded.board["lanes"], json!([]));
        assert_eq!(loaded.today["items"], json!([]));
        assert!(config_dir.join(board_repo::FILE_NAME).is_file());
        assert!(config_dir.join(today_repo::FILE_NAME).is_file());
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
fn reminders_file_round_trips_as_reminders_yml() {
    let dir = temp_dir("reminders-roundtrip");
    let reminders = seed::shared().reminders_saved;
    assert!(!reminders.is_empty(), "种子应提供 r1–r5 提醒");

    reminder_repo::save(&dir, &reminders).expect("写 reminders.yml");
    assert!(dir.join("reminders.yml").is_file(), "应写成 reminders.yml");

    let loaded = reminder_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded.reminders_saved, reminders, "提醒落盘再读回应一致");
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
fn today_file_round_trips_as_today_yml() {
    let dir = temp_dir("today-roundtrip");
    let today = sample_data().today;

    today_repo::save(&dir, &today).expect("写 today.yml");
    assert!(dir.join("today.yml").is_file(), "应写成 today.yml");

    let loaded = today_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded, today, "今日清单落盘再读回应一致");
}

#[test]
fn templates_file_round_trips_as_templates_yml() {
    let dir = temp_dir("templates-roundtrip");
    let templates = sample_data().templates;

    task_repo::save_templates(&dir, &templates).expect("写 templates.yml");
    assert!(dir.join("templates.yml").is_file(), "应写成 templates.yml");

    let loaded = task_repo::load_templates(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded, templates, "模板落盘再读回应一致");
}
