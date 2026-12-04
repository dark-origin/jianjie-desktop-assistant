//! 音频时长解析集成用例：用项目自带的示例音频验证 symphonia 探测。
//!
//! 示例文件在 `data/Audio/`（文件名里带时长，如「夏日大雨_22秒」），
//! 文件缺失时跳过，不当作失败——时长能力依赖真实媒体样本。

use jianjie_desktop_assistant_lib::app::media_meta::probe_media;
use jianjie_desktop_assistant_lib::repo::paths;

/// 从文件名提取「_NN秒」标记的秒数；没有标记返回 0。
fn expected_seconds(name: &str) -> u32 {
    let Some(pos) = name.rfind('_') else {
        return 0;
    };
    let tail = &name[pos + 1..];
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    let ok = tail.contains("秒") && !digits.is_empty();
    if ok {
        digits.parse().unwrap_or(0)
    } else {
        0
    }
}

#[test]
fn audio_duration_matches_file_name_marker() {
    let dir = paths::data_dir().join("Audio");
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("[probe] 跳过：data/Audio 目录不存在");
        return;
    };
    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let expected = expected_seconds(name);
        if expected == 0 {
            continue;
        }
        let info = probe_media(&path);
        eprintln!(
            "[probe] {name}: 文件名标记 {expected}s，解析 {}s（{} 字节）",
            info.duration_secs, info.size
        );
        assert!(
            (info.duration_secs as i64 - expected as i64).abs() <= 2,
            "「{name}」时长解析 {}/{}s 偏差超过 2 秒",
            info.duration_secs,
            expected
        );
        checked += 1;
    }
    if checked > 0 {
        eprintln!("[probe] 共核对 {checked} 个示例音频的时长");
    }
}
