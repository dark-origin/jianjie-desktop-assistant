//! repo 层的落盘行为：备份、损坏恢复、缺文件、原子写，以及共享域的完整往返。
//!
//! 内容库来自内容目录扫描、不落盘，因此往返用例只覆盖设置、提醒、模板、看板与今日。
//!
//! 全部用例都在 `CARGO_TARGET_TMPDIR` 下的独立目录做真实读写，跑完不残留。

use std::fs;
use std::path::PathBuf;

use jianjie_desktop_assistant_lib::app::store::{DOMAINS, SharedStore};
use jianjie_desktop_assistant_lib::domain::error::CODE_STORAGE;
use jianjie_desktop_assistant_lib::domain::model::{AppConfig, Library, SharedData};
use jianjie_desktop_assistant_lib::repo::{self, config_repo, task_repo};
use serde_json::{json, Value};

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

/// 一份六个域都非空的样例数据。
fn sample_data() -> SharedData {
    SharedData {
        config_saved: AppConfig::default(),
        config_applied: AppConfig::default(),
        reminders_saved: Vec::new(),
        library: Library {
            items: Vec::new(),
            default_video_id: None,
        },
        templates: json!([{ "id": "tpl-1", "name": "深度工作" }]),
        board: json!({ "lanes": [], "lines": 2, "laneWidth": 320 }),
        today: json!({ "items": [{ "id": "task-1", "title": "写周报" }] }),
    }
}

#[test]
fn write_keeps_previous_file_as_backup() {
    let dir = temp_dir("backup");
    let path = dir.join("value.json");

    repo::write_json_with_backup(&path, &json!({ "n": 1 })).expect("首次写入");
    assert!(
        !dir.join("value.json.bak").exists(),
        "首次落盘没有旧文件，不应产生备份"
    );

    repo::write_json_with_backup(&path, &json!({ "n": 2 })).expect("第二次写入");
    let main: Value = repo::read_json(&path).expect("读正式文件").expect("应存在");
    let backup: Value = repo::read_json(&dir.join("value.json.bak"))
        .expect("读备份")
        .expect("应存在");

    assert_eq!(main, json!({ "n": 2 }));
    assert_eq!(backup, json!({ "n": 1 }), "备份应是上一次的完整内容");
}

#[test]
fn corrupt_file_recovers_from_backup() {
    let dir = temp_dir("recover");
    let path = dir.join("value.json");

    repo::write_json_with_backup(&path, &json!({ "v": 1 })).expect("首次写入");
    repo::write_json_with_backup(&path, &json!({ "v": 2 })).expect("第二次写入");
    fs::write(&path, "{ 这不是 JSON").expect("写坏正式文件");

    let value: Value = repo::read_json_with_recovery(&path)
        .expect("应能从备份恢复")
        .expect("应恢复出内容");

    assert_eq!(value, json!({ "v": 1 }), "应恢复为备份中的上一版数据");
}

#[test]
fn corrupt_file_without_backup_returns_error_with_path() {
    let dir = temp_dir("corrupt");
    let path = dir.join("value.json");
    fs::write(&path, "不是 JSON").expect("写坏正式文件");

    let err = repo::read_json_with_recovery::<Value>(&path).expect_err("无备份时应报错");

    assert_eq!(err.code, CODE_STORAGE);
    assert_eq!(err.file_path(), Some(path.as_path()));
    assert!(
        err.message.contains("JSON 解析失败"),
        "错误消息应说明解析失败，实际为：{}",
        err.message
    );
}

#[test]
fn missing_file_reads_as_none() {
    let dir = temp_dir("missing");
    let path = dir.join("absent.json");

    assert!(
        repo::read_json::<Value>(&path)
            .expect("缺文件不是错误")
            .is_none()
    );
    assert!(
        SharedStore::load_from(&dir)
            .expect("缺文件不是错误")
            .is_none(),
        "没有完整存档时应返回 None，交给前端播种"
    );
}

#[test]
fn interrupted_write_keeps_old_content() {
    let dir = temp_dir("atomic");
    let path = dir.join("value.json");
    let tmp = dir.join("value.json.tmp");

    repo::write_json(&path, &json!({ "v": 1 })).expect("首次写入");
    // 模拟上次写入在改名之前被打断，只留下半截临时文件。
    fs::write(&tmp, "{ 半截").expect("写入临时文件");

    let value: Value = repo::read_json(&path).expect("读正式文件").expect("应存在");
    assert_eq!(value, json!({ "v": 1 }), "正式文件应保持上一次的完整内容");

    repo::write_json(&path, &json!({ "v": 2 })).expect("再次写入");
    assert!(!tmp.exists(), "改名成功后临时文件不应残留");
    assert_eq!(
        repo::read_json::<Value>(&path).expect("读正式文件"),
        Some(json!({ "v": 2 }))
    );
}

#[test]
fn save_domains_writes_four_files_and_reloads() {
    let dir = temp_dir("roundtrip");
    let data = sample_data();
    let mut store = SharedStore::default();
    let (_, written) = store.init(data.clone());
    assert!(written, "首次初始化应写入");

    let domains: Vec<String> = DOMAINS.iter().map(|name| (*name).to_string()).collect();
    store.save_domains(&dir, &domains).expect("四域落盘");

    for file_name in [
        config_repo::FILE_NAME,
        task_repo::TEMPLATES_FILE,
        task_repo::BOARD_FILE,
        task_repo::TODAY_FILE,
    ] {
        assert!(
            dir.join(file_name).is_file(),
            "{file_name} 应出现在应用数据目录"
        );
    }
    assert!(
        !dir.join("library.json").exists(),
        "内容库来自目录扫描，不应产生 library.json"
    );

    let loaded = SharedStore::load_from(&dir)
        .expect("应能读回")
        .expect("四个文件齐全时应返回数据");
    assert_eq!(loaded, data, "落盘再读回应与内存数据一致");
    assert!(
        loaded.library.items.is_empty(),
        "内容库不落盘，读回的应是空库"
    );
}

#[test]
fn save_domains_skips_unchanged_domains() {
    let dir = temp_dir("partial");
    let mut store = SharedStore::default();
    store.init(sample_data());
    store
        .save_domains(&dir, &["board".to_string()])
        .expect("只写看板");

    assert!(dir.join(task_repo::BOARD_FILE).is_file());
    assert!(!dir.join(config_repo::FILE_NAME).exists());
    assert!(!dir.join(task_repo::TODAY_FILE).exists());
}
