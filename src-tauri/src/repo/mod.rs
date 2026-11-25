//! 落盘层：把状态写成 JSON 文件，读回时缺文件视为「还没有保存过」。
//!
//! 写入采用「临时文件 + 同目录改名」的原子方式：先把完整内容写进 `*.tmp`，
//! 再改名覆盖正式文件。进程在写入途中被打断时，正式文件仍是上一次的完整内容。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

/// 读取并反序列化 JSON 文件。
///
/// # Errors
///
/// 文件存在但无法读取或内容不是合法 JSON 时返回错误；文件不存在时返回 `Ok(None)`。
pub fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

/// 以原子方式把值写成 JSON 文件，覆盖同名旧文件。
///
/// # Errors
///
/// 序列化失败或临时文件写入、改名失败时返回错误。
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let tmp_path = temp_path_for(path);
    fs::write(&tmp_path, text)?;
    fs::rename(&tmp_path, path)
}

/// 由目标路径推导同目录临时文件名：`settings.json` → `settings.json.tmp`。
fn temp_path_for(path: &Path) -> PathBuf {
    let mut file_name = path.file_name().unwrap_or_default().to_os_string();
    file_name.push(".tmp");
    path.with_file_name(file_name)
}
