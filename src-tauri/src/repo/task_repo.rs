//! 任务相关三个文件：`templates.json`、`board.json`、`today.json`。
//!
//! 模板、看板、今日清单的结构由前端负责，Rust 原样透传 JSON。

use std::path::Path;

use serde_json::Value;

use super::{read_json_with_recovery, write_json_with_backup};
use crate::domain::error::DomainError;

/// 模板列表文件名。
pub const TEMPLATES_FILE: &str = "templates.json";
/// 看板文件名。
pub const BOARD_FILE: &str = "board.json";
/// 今日清单文件名。
pub const TODAY_FILE: &str = "today.json";

/// 读取模板列表；文件不存在时返回 `Ok(None)`。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load_templates(dir: &Path) -> Result<Option<Value>, DomainError> {
    load_value(dir, TEMPLATES_FILE)
}

/// 保存模板列表。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save_templates(dir: &Path, templates: &Value) -> Result<(), DomainError> {
    save_value(dir, TEMPLATES_FILE, templates)
}

/// 读取看板；文件不存在时返回 `Ok(None)`。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load_board(dir: &Path) -> Result<Option<Value>, DomainError> {
    load_value(dir, BOARD_FILE)
}

/// 保存看板。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save_board(dir: &Path, board: &Value) -> Result<(), DomainError> {
    save_value(dir, BOARD_FILE, board)
}

/// 读取今日清单；文件不存在时返回 `Ok(None)`。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load_today(dir: &Path) -> Result<Option<Value>, DomainError> {
    load_value(dir, TODAY_FILE)
}

/// 保存今日清单。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save_today(dir: &Path, today: &Value) -> Result<(), DomainError> {
    save_value(dir, TODAY_FILE, today)
}

/// 读取一个原始 JSON 值文件。
fn load_value(dir: &Path, file_name: &str) -> Result<Option<Value>, DomainError> {
    read_json_with_recovery(&dir.join(file_name))
}

/// 写入一个原始 JSON 值文件。
fn save_value(dir: &Path, file_name: &str, value: &Value) -> Result<(), DomainError> {
    write_json_with_backup(&dir.join(file_name), value)
}
