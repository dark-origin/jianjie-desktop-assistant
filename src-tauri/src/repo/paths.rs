//! 应用运行目录约定：全部落盘路径都从这里派生，便于测试与便携重定向。
//!
//! 根目录优先级：环境变量 `JIANJIE_HOME`（测试与便携模式）→ 可执行文件所在
//! 目录向上找到的、含 `src-tauri/tauri.conf.json` 的项目根（开发态）→
//! 可执行文件所在目录（打包态即安装目录）。目录布局固定：
//!
//! ```text
//! <root>/config   配置与索引文件
//! <root>/data     业务数据（白噪音音频、内容库媒体）
//! <root>/cache    可重建的缓存
//! ```

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// 重定向根目录的环境变量名；测试与便携模式用它把落盘位置挪到临时目录。
pub const ROOT_ENV: &str = "JIANJIE_HOME";

/// 判定「开发态项目根」的标志文件，相对候选目录的两段路径。
const PROJECT_MARKER: (&str, &str) = ("src-tauri", "tauri.conf.json");

/// 根目录：`JIANJIE_HOME` → 开发态项目根 → 可执行文件所在目录。
///
/// 只解析路径，不创建目录；需要目录存在的调用方用下面的具体目录函数。
pub fn root_dir() -> PathBuf {
    if let Some(dir) = env::var_os(ROOT_ENV).filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(root) = exe_project_root() {
        return root;
    }
    exe_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// 配置与索引目录 `<root>/config`，不存在时创建。
pub fn config_dir() -> PathBuf {
    ensure(root_dir().join("config"))
}

/// 业务数据目录 `<root>/data`，不存在时创建。
pub fn data_dir() -> PathBuf {
    ensure(root_dir().join("data"))
}

/// 可重建缓存目录 `<root>/cache`，不存在时创建；合成提示音/白噪音 wav 落在这里。
pub fn cache_dir() -> PathBuf {
    ensure(root_dir().join("cache"))
}

/// 音频目录 `<root>/data/audio`，不存在时创建。
///
/// 历史目录名是大写的 `Audio`；首次访问时把旧目录整体改名成小写，老用户
/// 的音频文件与索引里的相对路径随之保持有效。
pub fn noise_audio_dir() -> PathBuf {
    let dir = data_dir().join("audio");
    let legacy = data_dir().join("Audio");
    if !dir.exists() && legacy.is_dir()
        && let Err(err) = std::fs::rename(&legacy, &dir)
    {
        eprintln!("[paths] 迁移音频目录 {} → {} 失败：{err}", legacy.display(), dir.display());
    }
    ensure(dir)
}

/// 视频目录 `<root>/data/video`，不存在时创建。
pub fn video_dir() -> PathBuf {
    ensure(data_dir().join("video"))
}

/// 图片目录 `<root>/data/picture`，不存在时创建。
pub fn picture_dir() -> PathBuf {
    ensure(data_dir().join("picture"))
}

/// 启动期一次性建立 config/data/cache 三个基础目录。
///
/// 单个目录创建失败由 [`ensure`] 打印告警，不阻断启动。
pub fn init_dirs() {
    config_dir();
    data_dir();
    cache_dir();
}

/// 从可执行文件所在目录逐级向上找含 `src-tauri/tauri.conf.json` 的目录。
fn exe_project_root() -> Option<PathBuf> {
    let mut dir = exe_dir()?;
    loop {
        if dir.join(PROJECT_MARKER.0).join(PROJECT_MARKER.1).is_file() {
            return Some(dir);
        }
        dir = dir.parent()?.to_path_buf();
    }
}

/// 可执行文件所在目录；取不到路径时返回 `None`，由调用方决定兜底。
fn exe_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    exe.parent().map(Path::to_path_buf)
}

/// 确保目录存在；创建失败只告警，仍返回路径，保证调用方能拼出完整错误信息。
fn ensure(dir: PathBuf) -> PathBuf {
    if let Err(err) = fs::create_dir_all(&dir) {
        eprintln!("[paths] 创建目录失败 {}：{err}", dir.display());
    }
    dir
}
