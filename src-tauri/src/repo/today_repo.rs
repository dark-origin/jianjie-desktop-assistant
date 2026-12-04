//! `today.yml`：今日清单。
//!
//! 清单的结构由前端定义、Rust 原样透传（YAML ⇄ `serde_json::Value`）；
//! 与计划看板分文件存放，各自变化只重写各自的文件（旧文件先备份成 `.bak`）。

use std::path::Path;

use serde_json::Value;

use super::{read_yaml_with_recovery, write_yaml_with_backup};
use crate::domain::error::DomainError;

/// 文件名。
pub const FILE_NAME: &str = "today.yml";

/// 读取今日清单；文件不存在时返回 `Ok(None)`，损坏且无备份可用时返回错误。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<Value>, DomainError> {
    read_yaml_with_recovery(&dir.join(FILE_NAME))
}

/// 保存今日清单：旧文件先备份，再原子写入。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(dir: &Path, today: &Value) -> Result<(), DomainError> {
    write_yaml_with_backup(&dir.join(FILE_NAME), today)
}
