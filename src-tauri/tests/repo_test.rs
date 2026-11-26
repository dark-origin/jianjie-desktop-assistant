//! repo 层的落盘行为：备份、损坏恢复、缺文件、原子写，YAML 文件名、SQLite 落点与六个域的往返。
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
use jianjie_desktop_assistant_lib::repo::{self, config_repo, db_repo, library_repo, paths, task_repo};
use serde_json::{json, Value};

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
        board: json!({ "lanes": [], "lines": 2, "laneWidth": 320 }),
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
            SharedStore::load_from()
                .expect("缺文件不是错误")
                .is_none(),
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
            task_repo::TEMPLATES_FILE,
            library_repo::FILE_NAME,
        ] {
            assert!(
                config_dir.join(file_name).is_file(),
                "{file_name} 应出现在配置目录"
            );
            assert!(file_name.ends_with(".yml"), "{file_name} 应是 YAML 文件名");
        }

        let db = home.join("data/jianjie.db");
        assert!(db.is_file(), "看板与今日清单应落进 data/jianjie.db");
        assert!(
            !config_dir.join("board.yml").exists(),
            "看板不再写 board.yml"
        );
        assert!(
            !config_dir.join("today.yml").exists(),
            "今日清单不再写 today.yml"
        );

        let loaded = SharedStore::load_from()
            .expect("应能读回")
            .expect("五个存档齐全时应返回数据");
        assert_eq!(loaded, data, "落盘再读回应与内存数据一致");
    });
}

#[test]
fn save_domains_skips_unchanged_domains() {
    with_home("partial", |home| {
        let config_dir = home.join("config");
        let db = home.join("data/jianjie.db");
        let mut store = SharedStore::default();
        store.init(sample_data());
        store
            .save_domains(&["board".to_string()])
            .expect("只写看板");

        assert!(db.is_file(), "只写看板也应建出数据库文件");
        assert!(
            db_repo::load_board(&db).expect("读看板").is_some(),
            "看板应写进数据库"
        );
        assert!(
            db_repo::load_today(&db).expect("读今日清单").is_none(),
            "未变化的今日清单不应写入"
        );
        assert!(!config_dir.join(config_repo::FILE_NAME).exists());
        assert!(!config_dir.join("today.yml").exists());
    });
}

#[test]
fn config_file_round_trips_as_settings_yml() {
    let dir = temp_dir("config-roundtrip");
    let config = AppConfig::default();

    config_repo::save(&dir, &config, &config, &[]).expect("写 settings.yml");

    let path = dir.join("settings.yml");
    assert!(path.is_file(), "应写成 settings.yml");
    let text = fs::read_to_string(&path).expect("读 settings.yml");
    assert!(
        text.contains("configSaved:"),
        "YAML 键应保持 camelCase，实际为：{text}"
    );

    let loaded = config_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded.config_saved, config);
    assert_eq!(loaded.config_applied, config);
    assert!(loaded.reminders_saved.is_empty());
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

#[test]
fn library_file_round_trips_as_library_yml() {
    let dir = temp_dir("library-roundtrip");
    let library = sample_data().library;

    library_repo::save(&dir, &library).expect("写 library.yml");
    assert!(dir.join("library.yml").is_file(), "应写成 library.yml");

    let loaded = library_repo::load(&dir)
        .expect("应能读回")
        .expect("文件应存在");
    assert_eq!(loaded, library, "内容库落盘再读回应一致");
}
