//! 白噪音库的落盘：库索引 `noise.yml` 与音频文件目录。
//!
//! 库索引放在配置目录（`<root>/config/noise.yml`）；音频文件放在数据目录下的
//! `noise/`，与库里的 `src` 一一对应。每次写入前把上一份库复制成
//! `noise.yml.bak`，主文件损坏时先用备份恢复，仍失败才回退默认库，
//! 避免整个设置页打不开。

use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::domain::error::DomainError;
use crate::domain::model::{CommandError, NoiseLibrary};
use crate::domain::noise::{command_error, sanitize};
use crate::repo;

/// 库索引文件名。
pub const FILE_NAME: &str = "noise.yml";

/// 读取白噪音库，并丢弃音频地址越界的条目。
pub fn load(app: &AppHandle) -> NoiseLibrary {
    load_at(&library_index_path(), &audio_dir(app))
}

/// 从指定库文件读取；主文件损坏时改用 `.bak`，都失败才回退默认库。
///
/// 读到的库会按 `allowed_dir` 校验音频地址，越界条目被丢弃。
pub fn load_at(path: &Path, allowed_dir: &Path) -> NoiseLibrary {
    let mut lib = match repo::read_yaml::<NoiseLibrary>(path) {
        Ok(Some(lib)) => lib,
        Ok(None) => NoiseLibrary::default(),
        Err(err) => load_backup(path, &err),
    };
    sanitize(&mut lib, allowed_dir);
    lib
}

/// 主文件解析失败时尝试备份文件，失败则告警并回退默认库。
fn load_backup(path: &Path, err: &DomainError) -> NoiseLibrary {
    let backup = backup_path(path);
    match repo::read_yaml::<NoiseLibrary>(&backup) {
        Ok(Some(lib)) => {
            eprintln!(
                "[noise] 读取 {} 失败，改用备份 {}：{err}",
                path.display(),
                backup.display()
            );
            lib
        }
        Ok(None) => {
            eprintln!(
                "[noise] 读取 {} 失败且没有备份，回退默认库：{err}",
                path.display()
            );
            NoiseLibrary::default()
        }
        Err(backup_err) => {
            eprintln!(
                "[noise] 读取 {} 与备份 {} 均失败，回退默认库：{err}；{backup_err}",
                path.display(),
                backup.display()
            );
            NoiseLibrary::default()
        }
    }
}

/// 原子写入白噪音库，写前把现有文件备份成 `.bak`。
///
/// # Errors
///
/// 配置目录无法创建或写文件失败时返回 `io`。
pub fn save(_app: &AppHandle, lib: &NoiseLibrary) -> Result<(), CommandError> {
    save_at(&library_index_path(), lib)
}

/// 原子写入指定库文件，写前把现有文件备份成 `.bak`。
///
/// # Errors
///
/// 父目录无法创建或写文件失败时返回 `io`。
pub fn save_at(path: &Path, lib: &NoiseLibrary) -> Result<(), CommandError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| command_error("io", format!("创建数据目录失败：{err}")))?;
    }
    backup_existing(path);
    repo::write_yaml(path, lib)
        .map_err(|err| command_error("io", format!("写入白噪音库失败：{err}")))
}

/// 把现有库文件复制成 `.bak`；文件不存在时忽略，复制失败只告警不阻断写入。
fn backup_existing(path: &Path) {
    if !path.exists() {
        return;
    }
    if let Err(err) = fs::copy(path, backup_path(path)) {
        eprintln!("[noise] 备份 {} 失败：{err}", path.display());
    }
}

/// 备份文件路径：`noise.yml` → `noise.yml.bak`。
fn backup_path(path: &Path) -> PathBuf {
    let mut file_name = path.file_name().unwrap_or_default().to_os_string();
    file_name.push(".bak");
    path.with_file_name(file_name)
}

/// 音频文件目录（`<root>/data/noise`），不存在时创建。
///
/// 参数 `_app` 只为保持命令层调用签名；目录已由 [`repo::paths`] 按运行根目录
/// 决定，与 Tauri 的应用数据目录无关。
pub fn audio_dir(_app: &AppHandle) -> PathBuf {
    repo::paths::noise_audio_dir()
}

/// 白噪音库索引路径：配置目录下的 `noise.yml`。
fn library_index_path() -> PathBuf {
    repo::paths::config_dir().join(FILE_NAME)
}
