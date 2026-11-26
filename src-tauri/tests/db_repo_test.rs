//! 业务数据库（`db_repo`）行为：缺库、往返、覆盖写、重开连接、损坏文件。
//!
//! 每个用例在 `CARGO_TARGET_TMPDIR` 下的独立目录建真实 SQLite 文件，
//! 覆盖建表、两域共库与坏文件报错；跑完不依赖外部服务。

use std::fs;
use std::path::PathBuf;

use jianjie_desktop_assistant_lib::domain::error::CODE_STORAGE;
use jianjie_desktop_assistant_lib::repo::db_repo;
use serde_json::{json, Value};

/// 为每个用例准备独立目录：同一用例重复运行时先清空。
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("db-repo-test")
        .join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("清理旧测试目录");
    }
    fs::create_dir_all(&dir).expect("建立测试目录");
    dir
}

/// 用例使用的数据库文件；父目录由 `db_repo::open` 负责创建。
fn db_file(name: &str) -> PathBuf {
    temp_dir(name).join("data/jianjie.db")
}

/// 看板数据：字段与 `SharedData.board` 的实际形状一致（前端原样透传）。
fn sample_board() -> Value {
    json!({
        "lanes": [
            {
                "id": "l1",
                "name": "上午",
                "color": "#4c8bf5",
                "folded": false,
                "row": 0,
                "mode": "card",
                "tasks": [
                    { "id": "t1", "title": "写周报", "level": 1, "done": false, "priority": "high" },
                    { "id": "t2", "title": "整理会议纪要", "level": 2, "done": true }
                ]
            },
            {
                "id": "l2",
                "name": "下午",
                "color": "#f5a742",
                "folded": true,
                "row": 1,
                "mode": "md",
                "tasks": []
            }
        ],
        "lines": 2,
        "laneWidth": 320
    })
}

/// 今日清单数据：字段与 `SharedData.today` 的实际形状一致。
fn sample_today() -> Value {
    json!({
        "items": [
            { "id": "n1", "title": "喝水", "level": 1, "done": false, "tags": ["健康"] },
            { "id": "n2", "title": "散步 20 分钟", "level": 1, "done": true },
            { "id": "n3", "title": "复盘", "level": 2, "done": false, "dueDate": "2026-11-27" }
        ]
    })
}

#[test]
fn missing_db_reads_as_none() {
    let path = db_file("missing");

    assert!(
        db_repo::load_board(&path).expect("缺库不是错误").is_none(),
        "还没有保存过看板时应返回 None"
    );
    assert!(
        db_repo::load_today(&path).expect("缺库不是错误").is_none(),
        "还没有保存过今日清单时应返回 None"
    );
    assert!(path.is_file(), "读取后应建出库文件与 store 表");
}

#[test]
fn board_round_trips_through_sqlite() {
    let path = db_file("board-roundtrip");
    let board = sample_board();

    db_repo::save_board(&path, &board).expect("写看板");

    let loaded = db_repo::load_board(&path)
        .expect("应能读回")
        .expect("记录应存在");
    assert_eq!(loaded["lanes"].as_array().map(Vec::len), Some(2), "分组数");
    assert_eq!(loaded["lanes"][0]["id"], "l1", "分组标识");
    assert_eq!(loaded["lanes"][0]["name"], "上午", "分组名称");
    assert_eq!(loaded["lanes"][0]["color"], "#4c8bf5", "分组配色");
    assert_eq!(loaded["lanes"][0]["folded"], false, "折叠状态");
    assert_eq!(loaded["lanes"][0]["row"], 0, "分组行号");
    assert_eq!(loaded["lanes"][0]["mode"], "card", "展示模式");
    assert_eq!(loaded["lanes"][0]["tasks"][0]["title"], "写周报", "任务标题");
    assert_eq!(loaded["lanes"][0]["tasks"][0]["level"], 1, "任务层级");
    assert_eq!(loaded["lanes"][0]["tasks"][0]["done"], false, "完成状态");
    assert_eq!(
        loaded["lanes"][0]["tasks"][0]["priority"], "high",
        "前端附加字段应原样保留"
    );
    assert_eq!(loaded["lanes"][1]["folded"], true, "第二个分组折叠状态");
    assert_eq!(loaded["lines"], 2, "分组行数");
    assert_eq!(loaded["laneWidth"], 320, "分组宽度");
    assert_eq!(loaded, board, "逐字段读回应与写入值完全一致");
}

#[test]
fn today_round_trips_through_sqlite() {
    let path = db_file("today-roundtrip");
    let today = sample_today();

    db_repo::save_today(&path, &today).expect("写今日清单");

    let loaded = db_repo::load_today(&path)
        .expect("应能读回")
        .expect("记录应存在");
    assert_eq!(loaded["items"].as_array().map(Vec::len), Some(3), "条目数");
    assert_eq!(loaded["items"][0]["title"], "喝水", "条目标题");
    assert_eq!(loaded["items"][0]["tags"][0], "健康", "前端附加标签");
    assert_eq!(loaded["items"][1]["done"], true, "完成状态");
    assert_eq!(loaded["items"][2]["level"], 2, "条目层级");
    assert_eq!(loaded["items"][2]["dueDate"], "2026-11-27", "截止日期");
    assert_eq!(loaded, today, "逐字段读回应与写入值完全一致");
}

#[test]
fn save_overwrites_previous_value() {
    let path = db_file("overwrite");

    db_repo::save_board(&path, &sample_board()).expect("首次写入");
    let updated = json!({ "lanes": [], "lines": 1, "laneWidth": 240 });
    db_repo::save_board(&path, &updated).expect("覆盖写入");

    let loaded = db_repo::load_board(&path).expect("读回").expect("应存在");
    assert_eq!(loaded, updated, "同域写入应覆盖旧值而不是追加");

    let conn = db_repo::open(&path).expect("重开连接");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM store WHERE domain = 'board'", [], |row| {
            row.get(0)
        })
        .expect("统计记录数");
    assert_eq!(rows, 1, "覆盖写后应只剩一条记录");
}

#[test]
fn board_and_today_share_one_db() {
    let path = db_file("shared");

    db_repo::save_board(&path, &sample_board()).expect("写看板");
    db_repo::save_today(&path, &sample_today()).expect("写今日清单");

    let conn = db_repo::open(&path).expect("重开连接");
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM store", [], |row| row.get(0))
        .expect("统计记录数");
    assert_eq!(rows, 2, "看板与今日清单应各占一行");

    assert_eq!(
        db_repo::load_board(&path).expect("读回看板"),
        Some(sample_board()),
        "重开连接后看板可读回"
    );
    assert_eq!(
        db_repo::load_today(&path).expect("读回今日清单"),
        Some(sample_today()),
        "重开连接后今日清单可读回"
    );
}

#[test]
fn corrupt_db_returns_error_with_path() {
    let path = db_file("corrupt");
    fs::create_dir_all(path.parent().expect("库文件应有父目录")).expect("建立数据目录");
    fs::write(&path, "this is not a sqlite database").expect("写入坏文件");

    let err = db_repo::load_board(&path).expect_err("坏库应报错而不是 panic");
    assert_eq!(err.code, CODE_STORAGE);
    assert_eq!(err.file_path(), Some(path.as_path()));
    assert!(
        err.message.contains("数据库"),
        "错误消息应说明数据库问题，实际为：{}",
        err.message
    );

    assert!(
        db_repo::save_today(&path, &sample_today()).is_err(),
        "坏库写入同样应报错"
    );
}
