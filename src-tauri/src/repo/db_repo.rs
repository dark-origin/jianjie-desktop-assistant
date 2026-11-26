//! 业务数据库：看板与今日清单存 SQLite（`<root>/data/jianjie.db`）。
//!
//! 两类数据都由前端定义结构、Rust 原样透传（`serde_json::Value` ⇄ JSON 文本），
//! 所以在库里只占一张两列表：`store(domain TEXT PRIMARY KEY, json TEXT NOT NULL)`。
//! 模板、设置、内容库与白噪音各自有 YAML/音频文件，不进这张表。
//!
//! 写入用单事务 UPSERT：同一次保存要么整体生效，要么整体回滚，不会留下半条记录。

use std::fs;
use std::io;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::domain::error::DomainError;

/// 看板在 `store` 表里的域标识。
pub const BOARD_DOMAIN: &str = "board";
/// 今日清单在 `store` 表里的域标识。
pub const TODAY_DOMAIN: &str = "today";

/// 建表语句；库首次打开时执行，已存在则无副作用。
const CREATE_STORE_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS store(domain TEXT PRIMARY KEY, json TEXT NOT NULL)";

/// 写入一条域数据；同域已存在时覆盖。
const UPSERT_DOMAIN: &str = "INSERT INTO store(domain, json) VALUES (?1, ?2) \
     ON CONFLICT(domain) DO UPDATE SET json = excluded.json";

/// 读取一条域数据。
const SELECT_DOMAIN: &str = "SELECT json FROM store WHERE domain = ?1";

/// 打开数据库并确保 `store` 表存在。
///
/// 父目录不存在时先创建；开启 WAL 便于读写并发。返回的连接已建表，可直接读写。
///
/// # Errors
///
/// 目录创建、数据库打开、建表任一步失败时返回带路径的 [`DomainError`]。
pub fn open(path: &Path) -> Result<Connection, DomainError> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|err| io_error(path, &err))?;
    }
    let mut conn = Connection::open(path).map_err(|err| db_error(path, &err))?;
    // 双实例（dev + 打包）并发写时先等锁而不是直接报 database is locked。
    if let Err(err) = conn.busy_timeout(std::time::Duration::from_secs(3)) {
        eprintln!("[db] 设置 busy_timeout 失败：{err}");
    }
    conn.execute_batch("PRAGMA journal_mode=WAL;")
        .map_err(|err| db_error(path, &err))?;
    let tx = conn.transaction().map_err(|err| db_error(path, &err))?;
    tx.execute_batch(CREATE_STORE_TABLE)
        .map_err(|err| db_error(path, &err))?;
    tx.commit().map_err(|err| db_error(path, &err))?;
    Ok(conn)
}

/// 读取看板；库里还没有这条记录时返回 `Ok(None)`。
///
/// # Errors
///
/// 打开数据库失败、查询失败或记录内容不是合法 JSON 时返回 [`DomainError`]。
pub fn load_board(path: &Path) -> Result<Option<Value>, DomainError> {
    load_domain(path, BOARD_DOMAIN)
}

/// 保存看板，覆盖同域旧记录。
///
/// # Errors
///
/// 打开数据库失败、序列化失败或写入失败时返回 [`DomainError`]。
pub fn save_board(path: &Path, board: &Value) -> Result<(), DomainError> {
    save_domain(path, BOARD_DOMAIN, board)
}

/// 读取今日清单；库里还没有这条记录时返回 `Ok(None)`。
///
/// # Errors
///
/// 打开数据库失败、查询失败或记录内容不是合法 JSON 时返回 [`DomainError`]。
pub fn load_today(path: &Path) -> Result<Option<Value>, DomainError> {
    load_domain(path, TODAY_DOMAIN)
}

/// 保存今日清单，覆盖同域旧记录。
///
/// # Errors
///
/// 打开数据库失败、序列化失败或写入失败时返回 [`DomainError`]。
pub fn save_today(path: &Path, today: &Value) -> Result<(), DomainError> {
    save_domain(path, TODAY_DOMAIN, today)
}

/// 读取一个域；记录不存在时返回 `Ok(None)`。
fn load_domain(path: &Path, domain: &str) -> Result<Option<Value>, DomainError> {
    let conn = open(path)?;
    let text = conn
        .query_row(SELECT_DOMAIN, params![domain], |row| row.get::<_, String>(0))
        .optional()
        .map_err(|err| db_error(path, &err))?;
    let Some(text) = text else {
        return Ok(None);
    };
    let value = serde_json::from_str(&text).map_err(|err| {
        DomainError::storage(format!("数据库中的 {domain} 不是合法 JSON：{err}"), path)
    })?;
    Ok(Some(value))
}

/// 在单事务里写入一个域，覆盖同域旧记录。
fn save_domain(path: &Path, domain: &str, value: &Value) -> Result<(), DomainError> {
    let text = serde_json::to_string(value)
        .map_err(|err| DomainError::storage(format!("{domain} 序列化失败：{err}"), path))?;
    let mut conn = open(path)?;
    let tx = conn.transaction().map_err(|err| db_error(path, &err))?;
    tx.execute(UPSERT_DOMAIN, params![domain, text])
        .map_err(|err| db_error(path, &err))?;
    tx.commit().map_err(|err| db_error(path, &err))
}

/// 把目录创建失败包装成带路径的领域错误。
fn io_error(path: &Path, err: &io::Error) -> DomainError {
    DomainError::storage(format!("数据库目录创建失败：{err}"), path)
}

/// 把数据库错误包装成带路径的领域错误。
fn db_error(path: &Path, err: &rusqlite::Error) -> DomainError {
    DomainError::storage(format!("数据库读写失败：{err}"), path)
}
