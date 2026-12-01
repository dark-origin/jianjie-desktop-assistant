//! 落盘层：设置、提醒、模板、看板与今日清单全部写成 `<root>/config/*.yml`。
//!
//! 配置文件统一放在 `<root>/config/`（见 [`paths`]），文件名见各子模块常量；
//! 内容库不落盘，由内容目录扫描填充内存。
//!
//! 写入采用「旧文件留备份 → 临时文件 → 同目录改名」的方式：
//! 1. 正式文件已存在时先复制成同名 `.bak`；
//! 2. 完整内容写进 `*.tmp`，再改名覆盖正式文件。
//!
//! 这样进程在写入途中被打断时正式文件仍是上一次的完整内容；正式文件内容
//! 损坏（YAML 解析失败）时，读取会自动退回 `.bak` 并打印告警。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::domain::error::DomainError;

pub mod board_repo;
pub mod config_repo;
pub mod paths;
pub mod reminder_repo;
pub mod task_repo;
pub mod today_repo;

/// 读取并反序列化 YAML 文件。
///
/// # Errors
///
/// 文件存在但无法读取或内容不是合法 YAML 时返回 [`DomainError`]；文件不存在时返回 `Ok(None)`。
pub fn read_yaml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, DomainError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(io_error(path, &err)),
    };
    serde_yaml_ng::from_str(&text).map(Some).map_err(|err| {
        eprintln!("[repo] 解析 YAML 失败 path={}：{err}", path.display());
        DomainError::storage(format!("YAML 解析失败：{err}"), path)
    })
}

/// 以原子方式把值写成 YAML 文件，覆盖同名旧文件。
///
/// 父目录不存在时先创建，避免首次落盘失败。
///
/// # Errors
///
/// 序列化失败或临时文件写入、改名失败时返回 [`DomainError`]。
pub fn write_yaml<T: Serialize>(path: &Path, value: &T) -> Result<(), DomainError> {
    let text = serde_yaml_ng::to_string(value).map_err(|err| {
        eprintln!("[repo] 序列化 YAML 失败 path={}：{err}", path.display());
        DomainError::storage(format!("YAML 序列化失败：{err}"), path)
    })?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| io_error(parent, &err))?;
    }
    let tmp_path = temp_path_for(path);
    fs::write(&tmp_path, text).map_err(|err| io_error(&tmp_path, &err))?;
    fs::rename(&tmp_path, path).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        io_error(path, &err)
    })
}

/// 写入前把旧文件复制为同名 `.bak`，再原子写入新内容。
///
/// 旧文件不存在（首次落盘）时不产生备份。
///
/// # Errors
///
/// 备份复制失败或写入失败时返回 [`DomainError`]。
pub fn write_yaml_with_backup<T: Serialize>(path: &Path, value: &T) -> Result<(), DomainError> {
    if path.exists() {
        let backup = backup_path_for(path);
        fs::copy(path, &backup).map_err(|err| io_error(&backup, &err))?;
    }
    write_yaml(path, value)
}

/// 读取 YAML；正式文件损坏时退回同名 `.bak` 并打印告警。
///
/// 正式文件不存在时直接返回 `Ok(None)`，不回退备份——那表示「还没有保存过」。
///
/// # Errors
///
/// 正式文件损坏且备份也不可用时，返回正式文件的原始错误。
pub fn read_yaml_with_recovery<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, DomainError> {
    match read_yaml(path) {
        Ok(value) => Ok(value),
        Err(err) if path.exists() => {
            let backup = backup_path_for(path);
            match read_yaml::<T>(&backup) {
                Ok(Some(value)) => {
                    eprintln!(
                        "[repo] {} 已损坏，改从备份 {} 恢复：{err}",
                        path.display(),
                        backup.display()
                    );
                    Ok(Some(value))
                }
                Err(backup_err) => {
                    eprintln!(
                        "[repo] 主文件与备份均无法恢复 path={} backup={}：主错误={err}；备份错误={backup_err}",
                        path.display(),
                        backup.display()
                    );
                    Err(err)
                }
                Ok(None) => {
                    eprintln!(
                        "[repo] 主文件损坏且备份不存在 path={} backup={}：{err}",
                        path.display(),
                        backup.display()
                    );
                    Err(err)
                }
            }
        }
        Err(err) => Err(err),
    }
}

/// 由目标路径推导同目录临时文件名：`settings.yml` → `settings.yml.tmp`。
fn temp_path_for(path: &Path) -> PathBuf {
    sibling_path_for(path, ".tmp")
}

/// 由目标路径推导同目录备份文件名：`settings.yml` → `settings.yml.bak`。
fn backup_path_for(path: &Path) -> PathBuf {
    sibling_path_for(path, ".bak")
}

/// 在文件名后追加后缀，得到同目录的兄弟路径。
fn sibling_path_for(path: &Path, suffix: &str) -> PathBuf {
    let mut file_name = path.file_name().unwrap_or_default().to_os_string();
    file_name.push(suffix);
    path.with_file_name(file_name)
}

/// 把 IO 错误包装成带路径的领域错误。
fn io_error(path: &Path, err: &io::Error) -> DomainError {
    DomainError::storage(format!("文件读写失败：{err}"), path)
}
