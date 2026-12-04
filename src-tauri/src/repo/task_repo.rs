//! 任务模板文件：`templates.yml`。
//!
//! 模板结构由前端负责，Rust 原样透传（YAML ⇄ `serde_json::Value`）。
//! 看板与今日清单另存 `board.yml`、`today.yml`，见 [`super::board_repo`]、[`super::today_repo`]。

use std::path::Path;

use serde_json::Value;

use super::{read_yaml_with_recovery, write_yaml_with_backup};
use crate::domain::error::DomainError;

/// 模板列表文件名。
pub const TEMPLATES_FILE: &str = "templates.yml";

/// 读取模板列表；文件不存在时返回 `Ok(None)`。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load_templates(dir: &Path) -> Result<Option<Value>, DomainError> {
    read_yaml_with_recovery(&dir.join(TEMPLATES_FILE))
}

/// 保存模板列表。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save_templates(dir: &Path, templates: &Value) -> Result<(), DomainError> {
    write_yaml_with_backup(&dir.join(TEMPLATES_FILE), templates)
}
