//! 媒体文件元数据缓存：时长、大小等探测结果的统一入口与 TTL 缓存。
//!
//! 项目里所有读取音视频媒体信息的操作统一走 [`probe_media`]：它按
//! 「路径 + 修改时间 + 大小」做缓存键，同一文件没变动时在 TTL 内直接返回
//! 缓存结果，避免每次重扫、打开设置页都重新解析容器头。缓存只在内存，
//! 不落任何配置文件；超过 [`CACHE_TTL`] 后自动失效重探。
//!
//! 时长解析按扩展名分派：音频用 symphonia 探测头，视频复用
//! [`crate::app::library_scan::probe_duration`]，图片无时长。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::app::library_scan;

/// 缓存条目有效期：媒体文件在这段时间内未变化就直接用缓存值。
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

/// 全局媒体元数据缓存；进程内共享，TTL 过期或文件变动后重新探测。
static CACHE: LazyLock<Mutex<HashMap<CacheKey, CachedMedia>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 缓存键：路径加文件指纹，文件被替换后旧键自然失效。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    /// 文件绝对路径。
    path: String,
    /// 修改时间（Unix 秒）；读不到时为 0。
    modified: u64,
    /// 文件字节数。
    size: u64,
}

/// 一条媒体文件的探测结果。
#[derive(Debug, Clone)]
pub struct MediaInfo {
    /// 时长，秒；图片或解析失败时为 0。
    pub duration_secs: u32,
    /// 文件字节数；读不到元数据时为 0。
    pub size: u64,
}

/// 命中缓存的一条记录，带写入时间用于判 TTL。
struct CachedMedia {
    /// 探测结果。
    info: MediaInfo,
    /// 写入缓存的时间。
    at: Instant,
}

/// 探测一条媒体文件的元信息（时长 + 大小），带 TTL 缓存。
///
/// 所有音视频时长读取统一走这里：命中未过期的缓存时零 IO 返回，
/// 否则解析容器头并写缓存。文件被替换（路径相同但修改时间或大小变化）
/// 会自动重新探测。
pub fn probe_media(path: &Path) -> MediaInfo {
    let Some(fingerprint) = fingerprint(path) else {
        return MediaInfo {
            duration_secs: 0,
            size: 0,
        };
    };
    let key = CacheKey {
        path: path.to_string_lossy().into_owned(),
        modified: fingerprint.0,
        size: fingerprint.1,
    };
    let mut cache = CACHE.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(hit) = cache.get(&key)
        && hit.at.elapsed() < CACHE_TTL
    {
        return hit.info.clone();
    }
    let info = MediaInfo {
        duration_secs: probe_duration(path),
        size: fingerprint.1,
    };
    // 顺手清理过期条目，避免长会话下缓存无限增长。
    cache.retain(|_, entry| entry.at.elapsed() < CACHE_TTL);
    cache.insert(key, CachedMedia {
        info: info.clone(),
        at: Instant::now(),
    });
    info
}

/// 生成文件指纹 `(修改时间, 大小)`；读不到元数据返回 `None`。
fn fingerprint(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((modified, meta.len()))
}

/// 按扩展名分派时长解析；音频走 symphonia，视频走既有容器头解析。
fn probe_duration(path: &Path) -> u32 {
    match extension_lower(path).as_deref() {
        Some("mp3" | "wav" | "ogg" | "m4a" | "flac") => audio_duration(path),
        Some("mp4" | "webm" | "mkv") => library_scan::probe_duration(path),
        _ => 0,
    }
}

/// 用 symphonia 只探格式头，不解码音频数据，读出总时长（秒）。
///
/// 探测失败时返回 0，界面显示为「—」，不阻塞导入或刷新流程。
fn audio_duration(path: &Path) -> u32 {
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let source = match std::fs::File::open(path) {
        Ok(file) => MediaSourceStream::new(
            Box::new(symphonia::core::io::ReadOnlySource::new(file)),
            MediaSourceStreamOptions::default(),
        ),
        Err(err) => {
            eprintln!("[media] 打开音频失败 {}：{err}", path.display());
            return 0;
        }
    };
    let mut hint = Hint::new();
    if let Some(ext) = extension_lower(path) {
        hint.with_extension(&ext);
    }
    let probe_result = symphonia::default::get_probe().format(
        &hint,
        source,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    );
    let mut format = match probe_result {
        Ok(result) => result.format,
        Err(err) => {
            eprintln!("[media] 音频格式探测失败 {}：{err}", path.display());
            return 0;
        }
    };
    // 通过首条包的时间基换算总时长：tracks 里的时间基是「每秒 tick 数」，
    // 第一包的 pts 加首包时长近似总长，对环境音这种短循环音频精度足够。
    let track = match format.tracks().first() {
        Some(track) => track.clone(),
        None => return 0,
    };
    // 容器直接给了总帧数与时间基时优先用，MP4/M4A、部分 FLAC 走这条快路。
    let params = &track.codec_params;
    if let (Some(frames), Some(tb)) = (params.n_frames, params.time_base) {
        let seconds = frames as f64 * (tb.numer as f64) / (tb.denom as f64);
        return u32::try_from(seconds.round() as i64).unwrap_or(0);
    }
    let tb = params
        .time_base
        .map(|tb| (tb.numer as f64) / (tb.denom as f64))
        .unwrap_or(0.0);
    let mut total_ticks: u64 = 0;
    loop {
        match format.next_packet() {
            Ok(packet) => {
                if packet.track_id() == track.id {
                    total_ticks = packet.ts().saturating_add(packet.dur());
                }
            }
            Err(symphonia::core::errors::Error::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(err) => {
                eprintln!("[media] 音频包读取提前结束 {}：{err}", path.display());
                break;
            }
        }
    }
    let seconds = (total_ticks as f64 * tb).round();
    u32::try_from(seconds as i64).unwrap_or(0)
}

/// 取小写扩展名；无扩展名返回 `None`。
fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .map(|value| value.to_string_lossy().to_lowercase())
}
