//! `settings.yml`：上次保存的设置与已生效的设置。
//!
//! 本文件只存设置；提醒列表单独落在 `reminders.yml`（见 [`super::reminder_repo`]），
//! 模板、看板与今日清单各自另有文件。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{read_yaml_with_recovery, write_yaml_with_backup};
use crate::domain::error::DomainError;
use crate::domain::model::AppConfig;

/// 文件名。
pub const FILE_NAME: &str = "settings.yml";

/// `settings.yml` 的内容。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    /// 上次保存的设置。
    #[serde(default)]
    pub config_saved: AppConfig,
    /// 已生效的设置。
    #[serde(default)]
    pub config_applied: AppConfig,
}

/// 写盘用的借用视图，避免为了落盘克隆整份设置。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfigFileRef<'a> {
    config_saved: &'a AppConfig,
    config_applied: &'a AppConfig,
}

/// 读取设置；文件不存在时返回 `Ok(None)`，损坏且无备份可用时返回错误。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<ConfigFile>, DomainError> {
    read_yaml_with_recovery(&dir.join(FILE_NAME))
}

/// 保存设置：旧文件先备份，再原子写入。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(
    dir: &Path,
    config_saved: &AppConfig,
    config_applied: &AppConfig,
) -> Result<(), DomainError> {
    let value = ConfigFileRef {
        config_saved,
        config_applied,
    };
    write_yaml_with_backup(&dir.join(FILE_NAME), &value)
}
