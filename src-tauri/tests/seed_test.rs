//! 默认种子数据：结构完整性、序列化往返，以及首次启动的落盘路径。
//!
//! 落盘用例用 `JIANJIE_HOME` 把根目录重定向到 `CARGO_TARGET_TMPDIR` 下的独立目录，
//! 并复用 `SharedStore` 的初始化与六域写盘，验证首启即产生 `config/settings.yml`
//! 与 `config/board.json`、`config/jianjie.db`。

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use jianjie_desktop_assistant_lib::app::store::{SharedStore, all_domains};
use jianjie_desktop_assistant_lib::domain::model::SharedData;
use jianjie_desktop_assistant_lib::domain::seed;
use jianjie_desktop_assistant_lib::repo::{config_repo, paths};
use serde_json::Value;

/// 串行访问 `JIANJIE_HOME` 的锁；环境变量进程级共享。
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// 为每个用例准备独立目录：同一用例重复运行时先清空。
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("seed-test")
        .join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("清理旧测试目录");
    }
    fs::create_dir_all(&dir).expect("建立测试目录");
    dir
}

/// 用例结束时清掉 `JIANJIE_HOME`，避免污染后续用例。
struct HomeEnvGuard;

impl Drop for HomeEnvGuard {
    fn drop(&mut self) {
        // SAFETY: edition 2024 的 `remove_var` 是 unsafe；调用方持有 `ENV_LOCK`，
        // 用例进程里没有其他线程并发读写环境变量。
        unsafe { std::env::remove_var(paths::ROOT_ENV) };
    }
}

/// 把 `JIANJIE_HOME` 指到新的临时目录后执行用例。
fn with_home<T>(name: &str, run: impl FnOnce(PathBuf) -> T) -> T {
    let _lock = ENV_LOCK.lock().expect("环境变量锁被污染");
    let home = temp_dir(name).join("nested/home");
    // SAFETY: 同上，已在 `ENV_LOCK` 内串行设置，且没有其他线程读取该变量。
    unsafe { std::env::set_var(paths::ROOT_ENV, &home) };
    let _guard = HomeEnvGuard;
    run(home)
}

/// 取数组字段，缺失时直接让用例失败。
fn array<'a>(value: &'a Value, keys: &[&str]) -> &'a Vec<Value> {
    let mut cursor = value;
    for key in keys {
        cursor = cursor.get(*key).expect("字段应存在");
    }
    cursor.as_array().expect("字段应是数组")
}

#[test]
fn shared_seed_round_trips_through_json() {
    let data = seed::shared();
    let text = serde_json::to_string(&data).expect("种子应能序列化");
    let restored: SharedData = serde_json::from_str(&text).expect("种子应能反序列化");
    assert_eq!(restored, data, "序列化往返后应完全一致");
}

#[test]
fn reminders_are_r1_to_r5() {
    let data = seed::shared();
    let ids: Vec<&str> = data
        .reminders_saved
        .iter()
        .map(|reminder| reminder.id.as_str())
        .collect();
    assert_eq!(data.reminders_saved.len(), 5, "应有五条提醒");
    assert_eq!(ids, ["r1", "r2", "r3", "r4", "r5"]);
}

#[test]
fn library_seeds_empty_for_content_scan() {
    let data = seed::shared();
    assert!(
        data.library.items.is_empty(),
        "内容库由内容目录扫描填充，种子应为空库"
    );
    assert!(
        data.library.default_video_id.is_none(),
        "空库不应有默认锁屏视频"
    );
}

#[test]
fn board_has_four_lanes_and_ten_tasks() {
    let data = seed::shared();
    let lanes = array(&data.board, &["lanes"]);
    assert_eq!(lanes.len(), 4, "应有四个分组");
    let task_count: usize = lanes.iter().map(|lane| array(lane, &["tasks"]).len()).sum();
    assert_eq!(task_count, 10, "分组内应共十个任务");
    let ids: Vec<&str> = lanes
        .iter()
        .map(|lane| lane["id"].as_str().expect("分组应有 id"))
        .collect();
    assert_eq!(ids, ["l1", "l2", "l3", "l4"]);
    assert_eq!(
        lanes[3]["folded"],
        Value::Bool(true),
        "l4「想法收集」默认折叠"
    );
}

#[test]
fn today_has_n1_to_n4_and_n2_done() {
    let data = seed::shared();
    let items = array(&data.today, &["items"]);
    let ids: Vec<&str> = items
        .iter()
        .map(|item| item["id"].as_str().expect("任务应有 id"))
        .collect();
    assert_eq!(ids, ["n1", "n2", "n3", "n4"]);
    assert_eq!(items[1]["done"], Value::Bool(true), "n2 应是已完成");
}

#[test]
fn templates_are_three_with_three_items_each() {
    let data = seed::shared();
    let templates = data.templates.as_array().expect("模板应是数组");
    assert_eq!(templates.len(), 3, "应有三个模板");
    for template in templates {
        assert_eq!(array(template, &["items"]).len(), 3, "每个模板三条条目");
    }
}

#[test]
fn first_launch_seeds_archive_files() {
    with_home("first-launch", |home| {
        let mut store = SharedStore::default();
        let (snapshot, written) = store.init(seed::shared());
        assert!(written, "空仓库首次初始化应写入");
        assert_eq!(snapshot.revision, 1, "首次播种版本号应为 1");

        store.save_domains(&all_domains()).expect("六域落盘");

        let settings = home.join("config").join(config_repo::FILE_NAME);
        assert!(settings.is_file(), "首启应写出 config/settings.yml");
        assert!(
            home.join("config/board.json").is_file(),
            "首启应写出 config/board.json"
        );
        assert!(
            home.join("config/jianjie.db").is_file(),
            "首启应创建 config/jianjie.db"
        );
        assert!(
            !home.join("config/todo.yml").exists(),
            "分文件方案下不应再写 todo.yml"
        );
        let stray_db = fs::read_dir(home.join("data"))
            .map(|entries| {
                entries.flatten().any(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("db"))
                })
            })
            .unwrap_or(false);
        assert!(!stray_db, "data/ 下不应出现旧 SQLite 存档");

        let loaded = SharedStore::load_from()
            .expect("应能读回")
            .expect("首启落盘后应能恢复完整存档");
        let seeded = seed::shared();
        assert_eq!(loaded.board.get("lanes"), seeded.board.get("lanes"));
        assert_eq!(loaded.today["items"].as_array().unwrap().len(), 4);
        for (actual, expected) in loaded.today["items"]
            .as_array()
            .unwrap()
            .iter()
            .zip(seeded.today["items"].as_array().unwrap())
        {
            assert_eq!(actual["id"], expected["id"]);
            assert_eq!(actual["title"], expected["title"]);
            assert_eq!(actual["level"], expected["level"]);
            assert_eq!(actual["done"], expected["done"]);
            assert!(actual["createdAt"].as_i64().is_some());
        }
        assert_eq!(loaded.templates.as_array().unwrap().len(), 3);
        assert!(
            loaded.templates[0]["items"][0]["createdAt"]
                .as_i64()
                .is_some()
        );
    });
}
