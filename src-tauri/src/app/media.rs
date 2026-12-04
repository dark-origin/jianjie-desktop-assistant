//! 锁屏提示音与白噪音的播放。
//!
//! 音频全部在 Rust 侧合成后交给系统播放，不依赖前端 WebAudio：
//! 提示音是三音上行/下行，白噪音是循环噪声；音量取已生效设置的对应字段。
//! 播放统一走 Windows 的 `PlaySound`（`winmm`），因此不需要新增 crate。
//!
//! 已知取舍：`PlaySound` 一次只能播一路声音，提示音会打断正在循环的白噪音，
//! 打断后不会自动接回。这是零依赖方案的上限，界面上的开关状态不受影响。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use crate::domain::model::AppConfig;

/// 提示音种类：休息开始（上行三音）或休息结束（下行三音）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueKind {
    /// 休息开始。
    Start,
    /// 休息结束。
    End,
}

/// 能播放提示音的目标；生产实现交给系统，测试注入假实现收集调用。
pub trait CueSink {
    /// 按音量播放一种提示音；音量已在调用前夹到 0–100。
    fn play_cue(&self, kind: CueKind, volume: u8);
}

/// 系统播放器：把提示音写成 wav 后交给 `PlaySound`。
#[derive(Debug, Default)]
pub struct SystemAudio;

impl CueSink for SystemAudio {
    fn play_cue(&self, kind: CueKind, volume: u8) {
        if let Err(err) = play_cue_file(kind, volume) {
            eprintln!("[audio] 提示音播放失败：{err}");
        }
    }
}

/// 按已生效设置播放提示音：开关关闭或音量为 0 时什么也不做。
///
/// # Errors
/// 合成或播放失败时返回错误消息，调用方记日志即可。
pub fn play_cue(config: &AppConfig, kind: CueKind) -> Result<(), String> {
    play_cue_with(config, kind, &SystemAudio)
}

/// 用指定播放目标播放提示音，测试用假实现替换系统音频。
///
/// # Errors
/// 音量合法时总会成功；保留 `Result` 是为了将来支持可失败的播放后端。
pub fn play_cue_with(config: &AppConfig, kind: CueKind, sink: &dyn CueSink) -> Result<(), String> {
    let enabled = match kind {
        CueKind::Start => config.cue_start,
        CueKind::End => config.cue_end,
    };
    if !enabled || config.cue_volume == 0 {
        return Ok(());
    }
    sink.play_cue(kind, config.cue_volume.min(100));
    Ok(())
}

/// 开始循环播放背景音乐。
///
/// `path` 为用户导入的音频文件；`None` 时退回合成白噪音，保证没有声源时仍有声音。
/// 音量通过重开文件生效（系统播放器没有单独的音量接口）。
///
/// # Errors
/// 文件不可读、合成或播放失败时返回错误消息。
pub fn start_white_noise(volume: u8, path: Option<&std::path::Path>) -> Result<(), String> {
    let volume = volume.min(100);
    if volume == 0 {
        stop_playback();
        NOISE_PLAYING.store(true, Ordering::SeqCst);
        return Ok(());
    }
    stop_playback();
    match path {
        Some(file) => {
            if !file.exists() {
                eprintln!("[audio] 背景音乐文件不存在，退回白噪音：{}", file.display());
                let fallback = noise_path(volume);
                write_wav(&fallback, &noise_samples(volume))?;
                play_file(&fallback, true)?;
            } else {
                // PlaySound 只接受 WAV：导入的 OGG/MP3 等先解码成缓存 WAV 再循环播放。
                match ensure_playable_wav(file) {
                    Ok(playable) => play_file(&playable, true)?,
                    Err(err) => {
                        eprintln!(
                            "[audio] 背景音乐解码失败，退回白噪音 path={}：{err}",
                            file.display()
                        );
                        let fallback = noise_path(volume);
                        write_wav(&fallback, &noise_samples(volume))?;
                        play_file(&fallback, true)?;
                    }
                }
            }
        }
        None => {
            let generated = noise_path(volume);
            write_wav(&generated, &noise_samples(volume))?;
            play_file(&generated, true)?;
        }
    }
    NOISE_PLAYING.store(true, Ordering::SeqCst);
    Ok(())
}

/// 调节背景音乐音量：正在播放时按新音量重开，未播放时什么也不做。
///
/// # Errors
/// 合成或播放失败时返回错误消息。
pub fn set_white_noise_volume(volume: u8, path: Option<&std::path::Path>) -> Result<(), String> {
    if !NOISE_PLAYING.load(Ordering::SeqCst) {
        return Ok(());
    }
    start_white_noise(volume, path)
}

/// 停止白噪音；未在播放时无副作用。
pub fn stop_white_noise() {
    stop_playback();
    NOISE_PLAYING.store(false, Ordering::SeqCst);
}

/// 白噪音当前是否在播放。
pub fn white_noise_playing() -> bool {
    NOISE_PLAYING.load(Ordering::SeqCst)
}

/// 白噪音播放状态；停止后界面不发声音，但开关仍由播放器视图保存。
static NOISE_PLAYING: AtomicBool = AtomicBool::new(false);

/// 白噪音 wav 的缓存目录：应用 cache 目录，音量进文件名，避免反复覆盖正在播放的文件。
static NOISE_DIR: LazyLock<PathBuf> = LazyLock::new(crate::repo::paths::cache_dir);

/// 提示音 wav 的缓存路径。
static CUE_FILES: LazyLock<Mutex<[Option<PathBuf>; 2]>> =
    LazyLock::new(|| Mutex::new([None, None]));

/// 单个音符的持续时长（秒）。
const NOTE_SECONDS: f64 = 0.7;

/// 相邻音符的间隔（秒）。
const NOTE_STEP: f64 = 0.13;

/// 音符峰值增益，再乘以用户音量比例。
const NOTE_PEAK: f64 = 0.2;

/// 白噪音满音量时的增益，避免噪声过响。
const NOISE_PEAK: f64 = 0.35;

/// 白噪音缓冲时长（秒）。
const NOISE_SECONDS: f64 = 2.0;

/// 采样率，音乐提示音与噪声共用。
const SAMPLE_RATE: u32 = 44_100;

/// 休息开始提示音：C5–E5–G5，上行。
const CUE_START: [f64; 3] = [523.25, 659.25, 783.99];

/// 休息结束提示音：G5–E5–C5，下行。
const CUE_END: [f64; 3] = [783.99, 659.25, 523.25];

/// 取音频缓存目录；合成 wav 复用同一批文件，按音量区分。
fn work_dir() -> &'static PathBuf {
    &NOISE_DIR
}

/// 白噪音 wav 路径。
fn noise_path(volume: u8) -> PathBuf {
    work_dir().join(format!("noise-{volume}.wav"))
}

/// 提示音 wav 路径；同一种音量复用同一个文件。
fn cue_path(kind: CueKind, volume: u8) -> PathBuf {
    let index = match kind {
        CueKind::Start => 0,
        CueKind::End => 1,
    };
    let name = match kind {
        CueKind::Start => "cue-start",
        CueKind::End => "cue-end",
    };
    let files = &CUE_FILES;
    let mut guard = files.lock().unwrap_or_else(|poison| {
        eprintln!("[audio] 提示音缓存锁中毒，继续使用最后一致状态：{poison}");
        poison.into_inner()
    });
    let wanted = work_dir().join(format!("{name}-{volume}.wav"));
    if guard[index].as_ref() != Some(&wanted) {
        guard[index] = Some(wanted.clone());
    }
    wanted
}

/// 播放提示音文件；先确保 wav 已生成。
fn play_cue_file(kind: CueKind, volume: u8) -> Result<(), String> {
    let path = cue_path(kind, volume);
    if !path.is_file() {
        let notes = match kind {
            CueKind::Start => CUE_START,
            CueKind::End => CUE_END,
        };
        write_wav(&path, &cue_samples(&notes, volume))?;
    }
    play_file(&path, false)
}

/// 把导入音频解码成可循环播放的 WAV 缓存。
///
/// Windows 的 `PlaySound` 只接受 WAV，而导入声源常见 OGG/MP3；
/// 这里统一解码成单声道 16 位 PCM，缓存键含修改时间与大小，源文件更换后重建。
fn ensure_playable_wav(file: &std::path::Path) -> Result<PathBuf, String> {
    if file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
    {
        return Ok(file.to_path_buf());
    }
    let meta = std::fs::metadata(file).map_err(|err| format!("读取音频元数据失败：{err}"))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let key = format!("{}|{modified}|{}", file.display(), meta.len());
    let cache = work_dir().join(format!("source-{:016x}.wav", stable_hash(&key)));
    if cache.is_file() {
        return Ok(cache);
    }
    let (samples, sample_rate) = decode_to_mono(file)?;
    write_wav_mono(&cache, &samples, sample_rate)?;
    Ok(cache)
}

/// 诊断入口：把导入音频转成可播放 WAV，返回缓存路径。
///
/// # Errors
/// 源文件不可读或解码失败时返回错误消息。
pub fn playable_wav(file: &std::path::Path) -> Result<PathBuf, String> {
    ensure_playable_wav(file)
}

/// FNV-1a 哈希，仅用于生成稳定的缓存文件名。
fn stable_hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 用 symphonia 解码音频，降混为单声道 16 位采样，返回采样与实际采样率。
fn decode_to_mono(file: &std::path::Path) -> Result<(Vec<i16>, u32), String> {
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let handle = std::fs::File::open(file).map_err(|err| format!("打开音频失败：{err}"))?;
    let source = MediaSourceStream::new(Box::new(handle), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = file.extension().and_then(|value| value.to_str()) {
        hint.with_extension(&ext.to_lowercase());
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|err| format!("音频格式探测失败：{err}"))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .first()
        .cloned()
        .ok_or_else(|| "音频没有可解码的轨道".to_string())?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|err| format!("找不到解码器：{err}"))?;
    let mut samples: Vec<i16> = Vec::new();
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(SAMPLE_RATE);
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(symphonia::core::errors::Error::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(err) => return Err(format!("读取音频包失败：{err}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = decoder
            .decode(&packet)
            .map_err(|err| format!("解码音频包失败：{err}"))?;
        sample_rate = decoded.spec().rate;
        append_mono(&decoded, &mut samples);
    }
    if samples.is_empty() {
        return Err("解码结果为空".to_string());
    }
    Ok((samples, sample_rate))
}

/// 把任意声道数与采样格式的解码结果降混成单声道 16 位 PCM。
fn append_mono(decoded: &symphonia::core::audio::AudioBufferRef<'_>, out: &mut Vec<i16>) {
    use symphonia::core::audio::{AudioBufferRef, Signal};

    macro_rules! mix {
        ($buf:expr, $convert:expr) => {{
            let channels = $buf.spec().channels.count().max(1);
            for frame in 0..$buf.frames() {
                let mut sum = 0.0f64;
                for channel in 0..channels {
                    let convert: fn(_) -> f64 = $convert;
                    sum += convert($buf.chan(channel)[frame]);
                }
                out.push(to_pcm(sum / channels as f64));
            }
        }};
    }

    match decoded {
        AudioBufferRef::F32(buf) => mix!(buf, |value: f32| f64::from(value)),
        AudioBufferRef::F64(buf) => mix!(buf, |value: f64| value),
        AudioBufferRef::S16(buf) => {
            mix!(buf, |value: i16| f64::from(value) / f64::from(i16::MAX))
        }
        AudioBufferRef::S32(buf) => {
            mix!(buf, |value: i32| f64::from(value) / 2_147_483_648.0)
        }
        AudioBufferRef::S8(buf) => {
            mix!(buf, |value: i8| f64::from(value) / 128.0)
        }
        AudioBufferRef::U8(buf) => {
            mix!(buf, |value: u8| (f64::from(value) - 128.0) / 128.0)
        }
        AudioBufferRef::S24(buf) => {
            mix!(buf, |value: symphonia::core::sample::i24| {
                f64::from(value.inner()) / 8_388_608.0
            })
        }
        AudioBufferRef::U16(buf) => {
            mix!(buf, |value: u16| {
                (f64::from(value) - 32_768.0) / 32_768.0
            })
        }
        AudioBufferRef::U24(buf) => {
            mix!(buf, |value: symphonia::core::sample::u24| {
                (f64::from(value.inner()) - 8_388_608.0) / 8_388_608.0
            })
        }
        AudioBufferRef::U32(buf) => {
            mix!(buf, |value: u32| {
                (f64::from(value) - 2_147_483_648.0) / 2_147_483_648.0
            })
        }
    }
}

/// 把单声道 16 位 PCM 写成指定采样率的 WAV。
fn write_wav_mono(path: &std::path::Path, samples: &[i16], sample_rate: u32) -> Result<(), String> {
    if let Some(dir) = path.parent()
        && let Err(err) = std::fs::create_dir_all(dir)
    {
        return Err(format!("创建音频目录失败：{err}"));
    }
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|err| format!("写入音频文件失败：{err}"))
}

/// 把浮点采样转成 16 位 PCM wav 并写入文件。
fn write_wav(path: &std::path::Path, samples: &[i16]) -> Result<(), String> {
    if let Some(dir) = path.parent()
        && let Err(err) = std::fs::create_dir_all(dir)
    {
        return Err(format!("创建音频目录失败：{err}"));
    }
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|err| format!("写入音频文件失败：{err}"))
}

/// 合成三音提示音；三个音符按固定间隔排在同一时间轴上，重叠处相加。
fn cue_samples(notes: &[f64; 3], volume: u8) -> Vec<i16> {
    let step = (NOTE_STEP * f64::from(SAMPLE_RATE)) as usize;
    let length = (NOTE_SECONDS * f64::from(SAMPLE_RATE)) as usize;
    let total = length + step * (notes.len() - 1);
    let mut mix = vec![0.0f64; total];
    let peak = NOTE_PEAK * (f64::from(volume.min(100)) / 100.0);
    for (index, frequency) in notes.iter().enumerate() {
        let offset = index * step;
        for sample in 0..length {
            let time = sample as f64 / f64::from(SAMPLE_RATE);
            let envelope = note_envelope(time);
            let wave = (std::f64::consts::TAU * frequency * time).sin();
            mix[offset + sample] += wave * envelope * peak;
        }
    }
    mix.into_iter().map(to_pcm).collect()
}

/// 单个音符的包络：25 毫秒淡入，结尾 50 毫秒淡出。
fn note_envelope(time: f64) -> f64 {
    let attack = 0.025;
    let release_start = NOTE_SECONDS - 0.05;
    if time < attack {
        time / attack
    } else if time > release_start {
        ((NOTE_SECONDS - time) / 0.05).max(0.0)
    } else {
        1.0
    }
}

/// 合成循环白噪音；用确定性伪随机，避免测试结果随进程抖动。
fn noise_samples(volume: u8) -> Vec<i16> {
    let length = (NOISE_SECONDS * f64::from(SAMPLE_RATE)) as usize;
    let peak = NOISE_PEAK * (f64::from(volume.min(100)) / 100.0);
    let mut state: u32 = 0x1234_5678;
    let mut samples = Vec::with_capacity(length);
    for _ in 0..length {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let unit = (state >> 8) as f64 / (u32::MAX >> 8) as f64 * 2.0 - 1.0;
        samples.push(to_pcm(unit * peak));
    }
    samples
}

/// 把 -1..=1 的浮点采样夹到 16 位 PCM 整数。
fn to_pcm(value: f64) -> i16 {
    (value.clamp(-1.0, 1.0) * f64::from(i16::MAX)) as i16
}

/// 让系统异步播放一个 wav 文件；`looping` 为真时循环。
#[cfg(windows)]
fn play_file(path: &std::path::Path, looping: bool) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let flags = SND_FILENAME | SND_ASYNC | SND_NODEFAULT | if looping { SND_LOOP } else { 0 };
    let ok = unsafe { PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), flags) };
    if ok == 0 {
        return Err(format!("系统拒绝播放音频：{}", path.display()));
    }
    Ok(())
}

/// 停止当前通过 `PlaySound` 播放的声音。
#[cfg(windows)]
fn stop_playback() {
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
    }
}

/// 非 Windows 环境没有实现的播放后端，返回明确错误供调用方记日志。
#[cfg(not(windows))]
fn play_file(path: &std::path::Path, _looping: bool) -> Result<(), String> {
    Err(format!(
        "当前平台没有音频后端，跳过的文件：{}",
        path.display()
    ))
}

/// 非 Windows 环境没有正在播放的声音。
#[cfg(not(windows))]
fn stop_playback() {}

/// 交给系统播放的标志：按文件播放、异步、不出现默认提示音。
#[cfg(windows)]
const SND_FILENAME: u32 = 0x0002_0000;
/// 异步播放，立即返回。
#[cfg(windows)]
const SND_ASYNC: u32 = 0x0001;
/// 循环播放，直到再次调用或停止。
#[cfg(windows)]
const SND_LOOP: u32 = 0x0008;
/// 资源不存在时不要回退到系统默认提示音。
#[cfg(windows)]
const SND_NODEFAULT: u32 = 0x0002;

// `winmm.dll` 的 `PlaySoundW`；只用文件名与停止两条路径，不需要新增 crate。
#[cfg(windows)]
#[link(name = "winmm")]
unsafe extern "system" {
    /// 播放或停止一个波形文件。
    fn PlaySoundW(psz_sound: *const u16, hmod: *mut core::ffi::c_void, fdw_sound: u32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 记录播放调用的假播放器。
    #[derive(Default)]
    struct RecordingSink {
        /// 收到的 `(kind, volume)` 列表。
        calls: Mutex<Vec<(CueKind, u8)>>,
    }

    impl CueSink for RecordingSink {
        fn play_cue(&self, kind: CueKind, volume: u8) {
            self.calls
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .push((kind, volume));
        }
    }

    /// 开关打开且音量非零时按设置音量播放一次。
    #[test]
    fn cue_plays_once_with_configured_volume() {
        let config = AppConfig {
            cue_volume: 45,
            ..AppConfig::default()
        };
        let sink = RecordingSink::default();
        play_cue_with(&config, CueKind::Start, &sink).expect("提示音路径不应失败");
        let calls = sink
            .calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        assert_eq!(*calls, vec![(CueKind::Start, 45)]);
    }

    /// 开关关闭时不发声。
    #[test]
    fn cue_skips_when_switch_off() {
        let config = AppConfig {
            cue_start: false,
            ..AppConfig::default()
        };
        let sink = RecordingSink::default();
        play_cue_with(&config, CueKind::Start, &sink).expect("关闭开关不应报错");
        assert!(
            sink.calls
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .is_empty()
        );
    }

    /// 音量为 0 时不发声。
    #[test]
    fn cue_skips_when_volume_zero() {
        let config = AppConfig {
            cue_volume: 0,
            ..AppConfig::default()
        };
        let sink = RecordingSink::default();
        play_cue_with(&config, CueKind::End, &sink).expect("零音量不应报错");
        assert!(
            sink.calls
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .is_empty()
        );
    }

    /// 合成出的 wav 头部合法，数据长度与采样一致。
    #[test]
    fn cue_wav_has_riff_header() {
        let samples = cue_samples(&CUE_START, 60);
        assert!(!samples.is_empty());
        let path = std::env::temp_dir().join("jianjie-media-test-cue.wav");
        write_wav(&path, &samples).expect("写入测试 wav 失败");
        let bytes = std::fs::read(&path).expect("读取测试 wav 失败");
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(bytes.len(), 44 + samples.len() * 2);
    }
}
