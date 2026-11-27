//! `todo.yml`：计划看板 board 与今日清单 today。
//!
//! 两个域的结构由前端定义、Rust 原样透传（YAML ⇄ `serde_json::Value`），
//! 合在同一个文件里是为了让「看板调整」与「今日清单勾选」共用一份存档。
//! 两域同文件，改动任一都整份重写（旧文件先备份成 `.bak`）。
//!
//! 旧版存档一律不迁移：`data/jianjie.db` 里的看板与今日清单，以及旧版
//! `settings.yml` 里的 `remindersSaved`（提醒列表已拆到 `reminders.yml`）。
//! 开发期无发布数据，首次启动直接用默认种子播种。

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{read_yaml_with_recovery, write_yaml_with_backup};
use crate::domain::error::DomainError;

/// 文件名。
pub const FILE_NAME: &str = "todo.yml";

/// `todo.yml` 的内容。
///
/// 字段没有 `serde` 默认值：缺字段视为文件损坏，由读取方报错或退回 `.bak`。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoFile {
    /// 计划看板。
    pub board: Value,
    /// 今日清单。
    pub today: Value,
}

/// 写盘用的借用视图，避免为了落盘克隆整份数据。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TodoFileRef<'a> {
    board: &'a Value,
    today: &'a Value,
}

/// 读取看板与今日清单；文件不存在时返回 `Ok(None)`，损坏且无备份可用时返回错误。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<TodoFile>, DomainError> {
    read_yaml_with_recovery(&dir.join(FILE_NAME))
}

/// 保存看板与今日清单：两域一起写，旧文件先备份，再原子写入。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(dir: &Path, board: &Value, today: &Value) -> Result<(), DomainError> {
    let value = TodoFileRef { board, today };
    write_yaml_with_backup(&dir.join(FILE_NAME), &value)
}
