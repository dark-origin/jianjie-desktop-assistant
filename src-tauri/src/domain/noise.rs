//! 白噪音声源规则：导入校验、删除与设置默认项。
//!
//! 这里只算数据与错误码，不读文件、不依赖 Tauri：命令层负责选文件、复制与落盘。

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::domain::model::{CommandError, NoiseItem, NoiseLibrary};

/// 单个音频文件的大小上限：20MB。
pub const MAX_NOISE_BYTES: u64 = 20 * 1024 * 1024;

/// 允许导入的音频扩展名。
pub const ALLOWED_EXT: [&str; 5] = ["mp3", "wav", "ogg", "m4a", "flac"];

/// 构造统一形状的命令错误。
pub fn command_error(code: &str, message: impl Into<String>) -> CommandError {
    CommandError {
        ok: false,
        code: code.into(),
        message: message.into(),
        stale: None,
    }
}

/// 用文件名、音频地址与大小生成一条导入声源。
///
/// 名称取文件主名（去扩展名），与现有条目重名时依次追加 ` (2)`、` (3)`；
/// id 取 `noise-<n>`，`n` 从现有导入声源的最大编号加一。
///
/// # Errors
///
/// 扩展名不在 [`ALLOWED_EXT`] 内返回 `extension`；超过 [`MAX_NOISE_BYTES`]
/// 返回 `too-large`；文件名取不到主名返回 `file-name`。
pub fn import_item(
    lib: &NoiseLibrary,
    file_name: &str,
    src: String,
    size: u64,
    duration: u32,
) -> Result<NoiseItem, CommandError> {
    let path = Path::new(file_name);
    let ext = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !ALLOWED_EXT.contains(&ext.as_str()) {
        return Err(command_error(
            "extension",
            "只支持 MP3、WAV、OGG、M4A、FLAC 音频文件。",
        ));
    }
    if size > MAX_NOISE_BYTES {
        return Err(command_error("too-large", "音频文件不能超过 20MB。"));
    }
    let base = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| command_error("file-name", "无法从文件名取到声源名称。"))?;
    Ok(NoiseItem {
        id: next_id(lib),
        name: unique_name(lib, &base),
        src,
        builtin: None,
        size,
        duration,
    })
}

/// 与现有条目重名时追加计数后缀。
fn unique_name(lib: &NoiseLibrary, base: &str) -> String {
    let mut name = base.to_string();
    let mut seq = 2;
    while lib.items.iter().any(|item| item.name == name) {
        name = format!("{base} ({seq})");
        seq += 1;
    }
    name
}

/// 生成下一个 `noise-<n>` id：从现有导入声源的最大编号加一。
fn next_id(lib: &NoiseLibrary) -> String {
    let max = lib
        .items
        .iter()
        .filter_map(|item| item.id.strip_prefix("noise-"))
        .filter_map(|tail| tail.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("noise-{}", max + 1)
}

/// 清理白噪音库：丢弃音频地址越界的条目，并修正无效的默认 id。
///
/// `src` 为空串的条目是历史内置声源残留，直接丢弃；`src` 非空时必须位于
/// `allowed_dir` 目录内，否则视为不可信数据丢弃。`default_id` 不在剩余条目里
/// 时回退到第一条，列表为空则置空串。
pub fn sanitize(lib: &mut NoiseLibrary, allowed_dir: &Path) {
    lib.items
        .retain(|item| !item.src.is_empty() && under_dir(Path::new(&item.src), allowed_dir));
    // 目录名统一成小写后，把索引里的历史大写目录段同步改写，避免展示旧路径。
    let canonical = normalize(allowed_dir);
    for item in &mut lib.items {
        let path = normalize(Path::new(&item.src));
        if let Ok(rest) = path.strip_prefix(&canonical) {
            let rewritten = canonical.join(rest);
            item.src = rewritten.to_string_lossy().into_owned();
        }
    }
    if !lib.items.iter().any(|item| item.id == lib.default_id) {
        lib.default_id = lib
            .items
            .first()
            .map(|item| item.id.clone())
            .unwrap_or_default();
    }
}

/// 判断 `path` 是否位于 `dir` 之下；按路径分量比较，Windows 上忽略大小写。
fn under_dir(path: &Path, dir: &Path) -> bool {
    let path = normalize(path);
    let dir = normalize(dir);
    let mut rest = path.components();
    dir.components().all(|part| match rest.next() {
        Some(found) => component_eq(found.as_os_str(), part.as_os_str()),
        None => false,
    })
}

/// 消掉 `.` 与 `..` 分量，得到可直接比较的路径。
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// 比较两个路径分量：Windows 文件系统不区分大小写。
fn component_eq(left: &OsStr, right: &OsStr) -> bool {
    if cfg!(windows) {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    } else {
        left == right
    }
}

/// 删除一条导入声源。
///
/// 删除默认项时把默认 id 回落到剩余第一条，剩余为空则置空串。
///
/// # Returns
/// 被删条目的音频地址，供命令层删除物理文件。
///
/// # Errors
///
/// 条目不存在返回 `not-found`；内置声源返回 `builtin`。
pub fn delete(lib: &mut NoiseLibrary, id: &str) -> Result<Option<String>, CommandError> {
    let index = position(lib, id)?;
    let removed = lib.items.remove(index);
    if lib.default_id == removed.id {
        lib.default_id = lib
            .items
            .first()
            .map(|item| item.id.clone())
            .unwrap_or_default();
    }
    Ok(Some(removed.src))
}

/// 设置默认声源。
///
/// # Errors
///
/// 条目不存在返回 `not-found`。
pub fn set_default(lib: &mut NoiseLibrary, id: &str) -> Result<(), CommandError> {
    let index = position(lib, id)?;
    lib.default_id = lib.items[index].id.clone();
    Ok(())
}

/// 按 id 找条目下标。
fn position(lib: &NoiseLibrary, id: &str) -> Result<usize, CommandError> {
    lib.items
        .iter()
        .position(|item| item.id == id)
        .ok_or_else(|| command_error("not-found", "声源不存在或已被删除。"))
}
