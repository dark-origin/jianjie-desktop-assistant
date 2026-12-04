//! `reminders.yml`：提醒列表。
//!
//! 锁屏提醒与弹窗提醒共用同一份列表，只是触发后呈现方式不同，
//! 因此只落一个文件，不按呈现方式拆分。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{read_yaml_with_recovery, write_yaml_with_backup};
use crate::domain::error::DomainError;
use crate::domain::model::Reminder;

/// 文件名。
pub const FILE_NAME: &str = "reminders.yml";

/// `reminders.yml` 的内容。
///
/// 字段没有 `serde` 默认值：YAML 合法但缺 `remindersSaved` 键同样视为文件损坏，
/// 由读取方报错或退回 `.bak`。缺键往往是旧版 `settings.yml` 残留或手工改写造成，
/// 静默按空列表读取会把用户提醒全部丢掉，因此宁可走损坏恢复。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderFile {
    /// 上次保存的提醒列表；锁屏与弹窗提醒共用。
    pub reminders_saved: Vec<Reminder>,
}

/// 写盘用的借用视图，避免为了落盘克隆整份提醒列表。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReminderFileRef<'a> {
    reminders_saved: &'a [Reminder],
}

/// 读取提醒列表；文件不存在时返回 `Ok(None)`，损坏且无备份可用时返回错误。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<ReminderFile>, DomainError> {
    read_yaml_with_recovery(&dir.join(FILE_NAME))
}

/// 保存提醒列表：旧文件先备份，再原子写入。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(dir: &Path, reminders: &[Reminder]) -> Result<(), DomainError> {
    let value = ReminderFileRef {
        reminders_saved: reminders,
    };
    write_yaml_with_backup(&dir.join(FILE_NAME), &value)
}
