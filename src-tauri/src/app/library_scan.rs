//! 内容目录扫描：把用户文件夹里的视频与图片变成内存内容库。
//!
//! 扫描扁平不递归，只认约定扩展名；条目 id 与标题都取文件名（去扩展名）。
//! 视频时长由容器头解析（MP4/MOV 的 `mvhd`、WebM/MKV 的 EBML `Duration`），
//! 解析失败或其它容器按 0 处理，前端据此当作「无时长」。封面优先用同目录同名
//! 图片，否则用 Windows Shell 缩略图缓存到便携根的 `cache/covers/<id>.png`；
//! 仍取不到就留空串。
//!
//! 扫描在后台线程执行，完成后把结果提交进共享仓库并广播 `data://changed`，
//! 各窗口据此刷新内容库、播放器与锁屏视图。

use std::collections::HashSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::app::engine;
use crate::app::state::{self, AppState};
use crate::domain::library as lib_rules;
use crate::domain::model::{Library, LibraryItem, LibraryKind};

/// 扫描支持的视频扩展名。
const VIDEO_EXTS: [&str; 5] = ["mp4", "webm", "mkv", "avi", "mov"];
/// 扫描支持的图片扩展名。
const IMAGE_EXTS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];
/// 视频封面的同目录同名候选扩展名。
const COVER_EXTS: [&str; 2] = ["jpg", "png"];

/// 一条扫描出来的内容，保留真实文件路径供封面与删除使用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedItem {
    /// 条目 id，等于文件名去扩展名。
    pub id: String,
    /// 内容类型。
    pub kind: LibraryKind,
    /// 标题，与 id 相同。
    pub title: String,
    /// 文件绝对路径。
    pub path: PathBuf,
    /// 封面文件路径；取不到封面时为 `None`。
    pub cover: Option<PathBuf>,
    /// 视频时长，秒；图片与解析失败的视频为 0。
    pub duration: u32,
}

/// 内容文件夹的绝对路径：设置里是空串时用 `data/video` 与 `data/picture` 两个子目录。
///
/// 设置项 `content_dir` 仍然有效：非空时两个类型共用它指定的根，导入分别落在
/// 其下的 `video` / `picture` 子目录；为空时用数据目录下的固定子目录。
pub fn content_dir(app: &AppHandle, kind: LibraryKind) -> PathBuf {
    let configured = app
        .try_state::<Mutex<AppState>>()
        .and_then(|manager| {
            let guard = state::lock(&manager);
            guard
                .store
                .data()
                .map(|data| data.config_applied.content_dir.trim().to_string())
        })
        .unwrap_or_default();
    let root = if configured.is_empty() {
        crate::repo::paths::data_dir()
    } else {
        PathBuf::from(configured)
    };
    match kind {
        LibraryKind::Video => root.join("video"),
        LibraryKind::Image => root.join("picture"),
    }
}

/// 封面缓存目录：便携存储根的 `cache/covers`，可随时删除重建。
pub fn covers_dir(_app: &AppHandle) -> PathBuf {
    crate::repo::paths::cache_dir().join("covers")
}

/// 触发一次后台扫描；共享数据还没初始化时什么也不做，等前端 `data_init`
/// 之后由 [`crate::app::commands::data_cmd`] 再调一次。
pub fn spawn(app: &AppHandle) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    if state::lock(&manager).store.data().is_none() {
        return;
    }
    let video_dir = content_dir(app, LibraryKind::Video);
    let picture_dir = content_dir(app, LibraryKind::Image);
    let covers = covers_dir(app);
    // 界面只展示一个「内容目录」提示，取视频目录；两个目录都放行资源访问。
    crate::app::commands::ui::lock_ui().library_dir = video_dir.display().to_string();
    allow_scope(app, &video_dir, &covers);
    allow_scope(app, &picture_dir, &covers);
    if let Err(err) = fs::create_dir_all(&covers) {
        eprintln!("[library] 创建封面目录失败 {}：{err}", covers.display());
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let scan_video = video_dir.clone();
        let scan_picture = picture_dir.clone();
        let scan_covers = covers.clone();
        let entries = tauri::async_runtime::spawn_blocking(move || {
            // 视频与图片分目录扫描，合并后仍按文件名排序。
            let mut all = scan_entries(&scan_video, &scan_covers);
            all.extend(scan_entries(&scan_picture, &scan_covers));
            all.sort_by(|a, b| a.id.cmp(&b.id));
            all
        })
        .await
        .unwrap_or_else(|err| {
            eprintln!("[library] 扫描任务失败：{err}");
            Vec::new()
        });
        let library = build_library(&entries, |path| file_url(&handle, path));
        apply(&handle, library);
    });
}

/// 删除一条内容对应的文件（按 id 匹配文件名去扩展名），返回被删路径。
///
/// 顺带清掉这条内容的封面缓存；文件不在目录里时返回 `None`，由调用方按
/// 「只删内存条目」处理。
pub fn delete_entry_file(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let entry = find_entry_file(app, id)?;
    let removed = match fs::remove_file(&entry) {
        Ok(()) => Some(entry),
        Err(err) => {
            eprintln!("[library] 删除文件失败 {}：{err}", entry.display());
            None
        }
    };
    let cached = covers_dir(app).join(format!("{id}.png"));
    if cached.is_file()
        && let Err(err) = fs::remove_file(&cached)
    {
        eprintln!("[library] 删除封面缓存失败 {}：{err}", cached.display());
    }
    removed
}

/// 在两个内容目录（video / picture）里找 id 对应的文件。
///
/// 都找不到时返回 `None`；被视频封面 sidecar 排除的图片也会被找到，
/// 但调用方只在删除与重命名时用它，与扫描的展示规则无冲突。
pub fn find_entry_file(app: &AppHandle, id: &str) -> Option<PathBuf> {
    entry_file_of(&content_dir(app, LibraryKind::Video), id)
        .or_else(|| entry_file_of(&content_dir(app, LibraryKind::Image), id))
}

/// 在目录里找 id 对应的文件：文件名去扩展名等于 id 的第一个文件。
pub fn entry_file_of(dir: &Path, id: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.is_file() && file_stem(path).as_deref() == Some(id))
}

/// 扫描一个目录，返回按文件名排序的条目。
///
/// 目录不存在或不可读时返回空清单（首次启动尚未建目录属于正常情况）。
/// 同名的多份文件（不同扩展名）只保留排序后的第一份，其余打印告警后跳过，
/// 保证 id 在清单内唯一。
pub fn scan_entries(dir: &Path, covers: &Path) -> Vec<ScannedItem> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = read_dir
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    files.sort_by_key(|path| file_name_lower(path));

    let sidecars = sidecar_names(&files);
    let mut used: HashSet<String> = HashSet::new();
    let mut items = Vec::new();
    for path in files {
        let Some(ext) = extension_lower(&path) else {
            continue;
        };
        let kind = if VIDEO_EXTS.contains(&ext.as_str()) {
            LibraryKind::Video
        } else if IMAGE_EXTS.contains(&ext.as_str()) {
            LibraryKind::Image
        } else {
            continue;
        };
        let Some(id) = file_stem(&path) else {
            continue;
        };
        if kind == LibraryKind::Image && sidecars.contains(&file_name_lower(&path)) {
            continue;
        }
        if !used.insert(id.clone()) {
            eprintln!("[library] 忽略重名内容：{}", path.display());
            continue;
        }
        let (duration, cover) = match kind {
            LibraryKind::Video => (
                // 时长探测统一走媒体元数据缓存，重复扫描不重复解析容器头。
                crate::app::media_meta::probe_media(&path).duration_secs,
                video_cover(&path, &covers.join(format!("{id}.png"))),
            ),
            LibraryKind::Image => (0, Some(path.clone())),
        };
        items.push(ScannedItem {
            id: id.clone(),
            kind,
            title: id,
            path,
            cover,
            duration,
        });
    }
    items
}

/// 把扫描结果转成共享数据里的内容库条目；媒体地址由调用方换成可请求的 URL。
pub fn build_library(entries: &[ScannedItem], url_of: impl Fn(&Path) -> Option<String>) -> Library {
    let items = entries
        .iter()
        .map(|entry| {
            let url = url_of(&entry.path).unwrap_or_default();
            LibraryItem {
                id: entry.id.clone(),
                kind: entry.kind,
                title: entry.title.clone(),
                cover: entry.cover.as_deref().and_then(&url_of).unwrap_or_default(),
                src: url,
                duration: entry.duration,
                tip: String::new(),
                alt: entry.title.clone(),
            }
        })
        .collect();
    Library {
        items,
        default_video_id: None,
    }
}

/// 读取容器头解析视频时长（秒）；不认识的容器或解析失败返回 0。
pub fn probe_duration(path: &Path) -> u32 {
    let ext = extension_lower(path).unwrap_or_default();
    let seconds = match ext.as_str() {
        "mp4" | "mov" => mp4_duration(path),
        "webm" | "mkv" => ebml_duration(path),
        _ => None,
    };
    seconds.unwrap_or(0)
}

/// 把扫描结果提交进共享仓库，校正默认视频后广播。
fn apply(app: &AppHandle, library: Library) {
    let Some(manager) = app.try_state::<Mutex<AppState>>() else {
        return;
    };
    let changed = {
        let mut guard = state::lock(&manager);
        let Some(mut data) = guard.store.data().cloned() else {
            return;
        };
        let previous = data.library.default_video_id.clone();
        data.library = library;
        lib_rules::keep_default_video(&mut data.library, previous.as_deref());
        let base = guard.store.snapshot().revision;
        match guard.store.commit(base, data) {
            Ok((_, changed)) => changed,
            Err(err) => {
                eprintln!("[library] 扫描结果提交失败：{}", err.message);
                return;
            }
        }
    };
    engine::after_data_changed(app, &changed);
    crate::app::commands::data_cmd::notify(app);
    // 重扫完成后给每个页签推一次视图，设置中心的列表立即更新。
    crate::app::commands::library_cmd::publish(app, LibraryKind::Video);
    crate::app::commands::library_cmd::publish(app, LibraryKind::Image);
}

/// 放行内容目录与封面目录的 asset 协议读取。
fn allow_scope(app: &AppHandle, dir: &Path, covers: &Path) {
    let scope = app.asset_protocol_scope();
    for path in [dir, covers] {
        if let Err(err) = scope.allow_directory(path, true) {
            eprintln!("[library] 放行资源目录失败 {}：{err}", path.display());
        }
    }
}

/// 给文件路径换出 WebView 可请求的 asset URL。
fn file_url(app: &AppHandle, path: &Path) -> Option<String> {
    let window = app.webview_windows().into_values().next()?;
    match window.convert_file_src(path, None) {
        Ok(url) => Some(url),
        Err(err) => {
            eprintln!("[library] 生成文件地址失败 {}：{err}", path.display());
            None
        }
    }
}

/// 所有视频条目的同名封面文件名（小写），用于把它们从图片条目里排除。
fn sidecar_names(files: &[PathBuf]) -> HashSet<String> {
    let mut names = HashSet::new();
    for path in files {
        let Some(ext) = extension_lower(path) else {
            continue;
        };
        if !VIDEO_EXTS.contains(&ext.as_str()) {
            continue;
        }
        let Some(stem) = file_stem(path) else {
            continue;
        };
        for cover_ext in COVER_EXTS {
            let candidate = format!("{stem}.{cover_ext}").to_lowercase();
            if files.iter().any(|file| file_name_lower(file) == candidate) {
                names.insert(candidate);
            }
        }
    }
    names
}

/// 视频封面：同目录同名图片优先；否则用（或生成）缓存缩略图。
fn video_cover(video: &Path, cache: &Path) -> Option<PathBuf> {
    let stem = file_stem(video)?;
    let parent = video.parent()?;
    for ext in COVER_EXTS {
        for name in [
            format!("{stem}.{ext}"),
            format!("{stem}.{}", ext.to_uppercase()),
        ] {
            let candidate = parent.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if cache.is_file() {
        return Some(cache.to_path_buf());
    }
    if shell_cover(video, cache) {
        Some(cache.to_path_buf())
    } else {
        None
    }
}

/// 用系统缩略图把 `source` 缓存成 `target`；成功返回 `true`。
///
/// 扫描视频时用它补齐封面，测试也直接用它验证缓存链路。
pub fn render_cover(source: &Path, target: &Path) -> bool {
    shell_cover(source, target)
}

/// 用 Windows Shell 缩略图生成封面；失败只告警，不影响扫描。
#[cfg(windows)]
fn shell_cover(source: &Path, target: &Path) -> bool {
    // 重扫与重命名可能同时触发两次扫描，两条线程会为同一条目生成同一张封面；
    // 串行化写入并先把「已经生成好」当成功，避免后到的一次拿 Status 7。
    static COVER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = COVER_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if target.is_file() {
        return true;
    }
    match thumb::save_thumbnail(source, target) {
        Ok(()) => true,
        Err(err) => {
            // 另一条线程可能刚写完同样的封面，此时失败不算错误。
            if target.is_file() {
                return true;
            }
            eprintln!("[library] 生成封面失败 {}：{err}", source.display());
            false
        }
    }
}

/// 非 Windows 平台没有 Shell 缩略图，直接按无封面处理。
#[cfg(not(windows))]
fn shell_cover(source: &Path, _target: &Path) -> bool {
    eprintln!("[library] 当前平台不支持缩略图：{}", source.display());
    false
}

/// 文件名（含扩展名）的小写形式，用于稳定排序与同名判断。
fn file_name_lower(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// 扩展名小写形式；没有扩展名时为 `None`。
fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
}

/// 文件名去扩展名；为空（如 `.gitignore`）时返回 `None`。
fn file_stem(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().trim().to_string();
    if stem.is_empty() { None } else { Some(stem) }
}

/// 解析 MP4/MOV 的 `moov` → `mvhd`：`duration / timescale` 取整到秒。
fn mp4_duration(path: &Path) -> Option<u32> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut offset = 0u64;
    while offset + 8 <= len {
        let (kind, header_len, size) = read_mp4_header(&mut file, offset, len)?;
        if size < header_len {
            return None;
        }
        if kind == *b"moov" {
            return mvhd_duration(&mut file, offset + header_len, (offset + size).min(len));
        }
        offset += size;
    }
    None
}

/// 读一个 MP4 box 头：返回 `(类型, 头长度, 总长度)`，支持 64 位长度。
fn read_mp4_header(file: &mut fs::File, offset: u64, len: u64) -> Option<([u8; 4], u64, u64)> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header).ok()?;
    let kind: [u8; 4] = header[4..8].try_into().ok()?;
    let size32 = u32::from_be_bytes(header[0..4].try_into().ok()?);
    match size32 {
        0 => Some((kind, 8, len - offset)),
        1 => {
            let mut extended = [0u8; 8];
            file.read_exact(&mut extended).ok()?;
            Some((kind, 16, u64::from_be_bytes(extended)))
        }
        size => Some((kind, 8, u64::from(size))),
    }
}

/// 在 `moov` 的子 box 里找 `mvhd` 并解析时长。
fn mvhd_duration(file: &mut fs::File, start: u64, end: u64) -> Option<u32> {
    let mut offset = start;
    while offset + 8 <= end {
        let (kind, header_len, size) = read_mp4_header(file, offset, end)?;
        if size < header_len {
            return None;
        }
        if kind == *b"mvhd" {
            let read_len = (size - header_len).min(32) as usize;
            let mut payload = vec![0u8; read_len];
            file.seek(SeekFrom::Start(offset + header_len)).ok()?;
            file.read_exact(&mut payload).ok()?;
            return parse_mvhd(&payload);
        }
        offset += size;
    }
    None
}

/// `mvhd` 载荷：版本 0 用 32 位时长，版本 1 用 64 位时长。
fn parse_mvhd(payload: &[u8]) -> Option<u32> {
    let version = *payload.first()?;
    let (scale, duration) = if version == 1 {
        (be_u32(payload, 20)?, be_u64(payload, 24)?)
    } else {
        (be_u32(payload, 12)?, u64::from(be_u32(payload, 16)?))
    };
    if scale == 0 {
        return None;
    }
    Some((duration as f64 / f64::from(scale)).round() as u32)
}

/// 解析 WebM/MKV 的 `Segment` → `Info` → `Duration × TimecodeScale`。
fn ebml_duration(path: &Path) -> Option<u32> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut offset = 0u64;
    while offset < len {
        let (id, id_len) = read_vint_id(&mut file, offset, len)?;
        let (size, size_len) = read_vint_size(&mut file, offset + id_len, len)?;
        let data_start = offset + id_len + size_len;
        let data_end = match size {
            Some(size) => (data_start + size).min(len),
            None => len,
        };
        if id == 0x1853_8067 {
            return segment_duration(&mut file, data_start, data_end);
        }
        offset = data_end;
    }
    None
}

/// 在 `Segment` 里找 `Info`，读出时长与时间刻度。
fn segment_duration(file: &mut fs::File, start: u64, end: u64) -> Option<u32> {
    let mut offset = start;
    while offset < end {
        let (id, id_len) = read_vint_id(file, offset, end)?;
        let (size, size_len) = read_vint_size(file, offset + id_len, end)?;
        let data_start = offset + id_len + size_len;
        let Some(size) = size else {
            // 未知长度的元素（常见于流式写入的 Cluster）无法跳过，停止查找。
            return None;
        };
        let data_end = (data_start + size).min(end);
        if id == 0x1549_A966 {
            let (scale, duration) = info_duration(file, data_start, data_end)?;
            let seconds = duration? * scale as f64 / 1_000_000_000.0;
            return Some(seconds.round() as u32);
        }
        offset = data_end;
    }
    None
}

/// 在 `Info` 里取 `TimecodeScale`（缺省 1 毫秒）与 `Duration`（浮点秒的倍数）。
fn info_duration(file: &mut fs::File, start: u64, end: u64) -> Option<(u64, Option<f64>)> {
    let mut offset = start;
    let mut scale = 1_000_000u64;
    let mut duration = None;
    while offset < end {
        let (id, id_len) = read_vint_id(file, offset, end)?;
        let (size, size_len) = read_vint_size(file, offset + id_len, end)?;
        let Some(size) = size else {
            break;
        };
        let data_start = offset + id_len + size_len;
        let data_end = (data_start + size).min(end);
        match id {
            0x002A_D7B1 => scale = read_uint(file, data_start, size)?,
            0x0000_4489 => duration = read_float(file, data_start, size),
            _ => {}
        }
        offset = data_end;
    }
    Some((scale, duration))
}

/// 读 EBML 元素 id：保留标记位的原始字节值，最多 4 字节。
fn read_vint_id(file: &mut fs::File, offset: u64, len: u64) -> Option<(u64, u64)> {
    let first = read_byte(file, offset, len)?;
    let width = first.leading_zeros() as u64 + 1;
    if width > 4 || offset + width > len {
        return None;
    }
    let mut value = u64::from(first);
    for index in 1..width {
        value = (value << 8) | u64::from(read_byte(file, offset + index, len)?);
    }
    Some((value, width))
}

/// 读 EBML 元素长度：去掉标记位；`None` 表示「未知长度」。
fn read_vint_size(file: &mut fs::File, offset: u64, len: u64) -> Option<(Option<u64>, u64)> {
    let first = read_byte(file, offset, len)?;
    if first == 0 {
        return None;
    }
    let width = first.leading_zeros() as u64 + 1;
    if offset + width > len {
        return None;
    }
    let mask = 0xFFu8 >> width;
    let mut value = u64::from(first & mask);
    for index in 1..width {
        value = (value << 8) | u64::from(read_byte(file, offset + index, len)?);
    }
    let all_ones = (1u64 << (7 * width)) - 1;
    if value == all_ones {
        Some((None, width))
    } else {
        Some((Some(value), width))
    }
}

/// 读一个字节，越界或 IO 失败时为 `None`。
fn read_byte(file: &mut fs::File, offset: u64, len: u64) -> Option<u8> {
    if offset >= len {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut byte = [0u8; 1];
    file.read_exact(&mut byte).ok()?;
    Some(byte[0])
}

/// 读 1–8 字节的大端无符号整数。
fn read_uint(file: &mut fs::File, offset: u64, size: u64) -> Option<u64> {
    if size == 0 || size > 8 {
        return None;
    }
    let mut bytes = [0u8; 8];
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.read_exact(&mut bytes[..size as usize]).ok()?;
    Some(
        bytes[..size as usize]
            .iter()
            .fold(0u64, |acc, byte| (acc << 8) | u64::from(*byte)),
    )
}

/// 读 4 或 8 字节的大端浮点；其它长度视为没有时长。
fn read_float(file: &mut fs::File, offset: u64, size: u64) -> Option<f64> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    match size {
        4 => {
            let mut bytes = [0u8; 4];
            file.read_exact(&mut bytes).ok()?;
            Some(f64::from(f32::from_be_bytes(bytes)))
        }
        8 => {
            let mut bytes = [0u8; 8];
            file.read_exact(&mut bytes).ok()?;
            Some(f64::from_be_bytes(bytes))
        }
        _ => None,
    }
}

/// 从字节串里读大端 `u32`。
fn be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    bytes
        .get(offset..offset + 4)?
        .try_into()
        .ok()
        .map(u32::from_be_bytes)
}

/// 从字节串里读大端 `u64`。
fn be_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    bytes
        .get(offset..offset + 8)?
        .try_into()
        .ok()
        .map(u64::from_be_bytes)
}

/// Windows Shell 缩略图 + GDI+ 存 PNG。
#[cfg(windows)]
mod thumb {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::sync::LazyLock;

    use windows_sys::Win32::Foundation::SIZE;
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
    use windows_sys::Win32::Graphics::GdiPlus::{
        GdipCreateBitmapFromHBITMAP, GdipDisposeImage, GdipSaveImageToFile, GdiplusStartup,
        GdiplusStartupInput, GpBitmap, GpImage,
    };
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{
        SHCreateItemFromParsingName, SIIGBF, SIIGBF_THUMBNAILONLY,
    };
    use windows_sys::core::{GUID, HRESULT};

    /// `IShellItemImageFactory` 的 IID。
    const IID_IMAGE_FACTORY: GUID = GUID::from_u128(0xBCC18B79_BA16_442F_80C4_8A59C30C463B);
    /// GDI+ 内置 PNG 编码器的 CLSID。
    const CLSID_PNG_ENCODER: GUID = GUID::from_u128(0x557CF406_1A04_11D3_9A73_0000F81EF32E);
    /// 缩略图边长（像素）。
    const THUMB_SIZE: i32 = 640;

    /// `IShellItemImageFactory` 的虚表；前三个方法来自 `IUnknown`。
    #[repr(C)]
    struct ImageFactoryVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_image: unsafe extern "system" fn(*mut c_void, SIZE, SIIGBF, *mut HBITMAP) -> HRESULT,
    }

    /// 进程内只启动一次 GDI+；失败结果缓存下来，后续调用直接复用错误。
    static GDI_PLUS: LazyLock<Result<(), String>> = LazyLock::new(|| unsafe {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0usize;
        let status = GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        if status == 0 {
            Ok(())
        } else {
            Err(format!("GDI+ 初始化失败：Status {status}"))
        }
    });

    /// 取 Shell 缩略图并写成 PNG；任何一步失败都返回可读的错误消息。
    ///
    /// 先写到同目录的临时文件再改名：任何一步失败都不会留下半张封面，
    /// 也不会因目标文件被占用而把整次生成判成失败。
    pub fn save_thumbnail(source: &Path, target: &Path) -> Result<(), String> {
        if let Err(err) = &*GDI_PLUS {
            return Err(err.clone());
        }
        let bitmap = shell_bitmap(source)?;
        let temp = temp_cover_path(target);
        let result = save_png(bitmap, &temp);
        unsafe { DeleteObject(bitmap) };
        if let Err(err) = result {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        if let Some(parent) = target.parent()
            && let Err(err) = std::fs::create_dir_all(parent)
        {
            let _ = std::fs::remove_file(&temp);
            return Err(format!("创建封面目录失败：{err}"));
        }
        std::fs::rename(&temp, target).map_err(|err| {
            let _ = std::fs::remove_file(&temp);
            format!("落位封面失败：{err}")
        })
    }

    /// 临时封面路径：`<target>.<进程号>.<序号>.tmp`，避免并发扫描互相覆盖。
    fn temp_cover_path(target: &Path) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let mut name = target.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.{seq}.tmp", std::process::id()));
        target.with_file_name(name)
    }

    /// 申请 `IShellItemImageFactory` 并取缩略图位图。
    fn shell_bitmap(source: &Path) -> Result<HBITMAP, String> {
        let wide: Vec<u16> = source
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            // 同一个线程重复初始化返回 S_FALSE，仍然需要配对 CoUninitialize。
            let needs_uninit = hr >= 0;
            let outcome = create_bitmap(&wide);
            if needs_uninit {
                CoUninitialize();
            }
            outcome
        }
    }

    /// 创建工厂对象并调用 `GetImage`。
    unsafe fn create_bitmap(wide: &[u16]) -> Result<HBITMAP, String> {
        let mut factory: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            SHCreateItemFromParsingName(
                wide.as_ptr(),
                std::ptr::null_mut(),
                &IID_IMAGE_FACTORY,
                &mut factory,
            )
        };
        if hr < 0 || factory.is_null() {
            return Err(format!("创建缩略图工厂失败：HRESULT 0x{hr:08X}"));
        }
        let vtbl = unsafe { *(factory as *const *const ImageFactoryVtbl) };
        if vtbl.is_null() {
            return Err("缩略图工厂虚表为空".to_string());
        }
        let mut bitmap: HBITMAP = std::ptr::null_mut();
        let size = SIZE {
            cx: THUMB_SIZE,
            cy: THUMB_SIZE,
        };
        let hr = unsafe { ((*vtbl).get_image)(factory, size, SIIGBF_THUMBNAILONLY, &mut bitmap) };
        unsafe { ((*vtbl).release)(factory) };
        if hr < 0 || bitmap.is_null() {
            return Err(format!("取缩略图失败：HRESULT 0x{hr:08X}"));
        }
        Ok(bitmap)
    }

    /// 把位图用 GDI+ 存成 PNG。
    fn save_png(bitmap: HBITMAP, target: &Path) -> Result<(), String> {
        let wide: Vec<u16> = target
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut image: *mut GpBitmap = std::ptr::null_mut();
        let status =
            unsafe { GdipCreateBitmapFromHBITMAP(bitmap, std::ptr::null_mut(), &mut image) };
        if status != 0 || image.is_null() {
            return Err(format!("转换位图失败：Status {status}"));
        }
        let status = unsafe {
            GdipSaveImageToFile(
                image as *mut GpImage,
                wide.as_ptr(),
                &CLSID_PNG_ENCODER,
                std::ptr::null(),
            )
        };
        unsafe { GdipDisposeImage(image as *mut GpImage) };
        if status != 0 {
            return Err(format!("保存封面失败：Status {status}"));
        }
        Ok(())
    }
}
