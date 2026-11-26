//! `library.json`：内容库条目与默认锁屏视频。

use std::path::Path;

use super::{read_json_with_recovery, write_json_with_backup};
use crate::domain::error::DomainError;
use crate::domain::model::Library;

/// 文件名。
pub const FILE_NAME: &str = "library.json";

/// 读取内容库；文件不存在时返回 `Ok(None)`。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<Library>, DomainError> {
    read_json_with_recovery(&dir.join(FILE_NAME))
}

/// 保存内容库：旧文件先备份，再原子写入。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(dir: &Path, library: &Library) -> Result<(), DomainError> {
    write_json_with_backup(&dir.join(FILE_NAME), library)
}
