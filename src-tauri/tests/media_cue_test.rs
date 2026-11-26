//! 提示音播放路径（`app::media`）的集成测试。
//!
//! 用假播放器收集调用，不真的出声；覆盖开关、音量与两种提示音的映射。

use std::sync::Mutex;

use jianjie_desktop_assistant_lib::app::media::{self, CueKind, CueSink};
use jianjie_desktop_assistant_lib::domain::model::AppConfig;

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

impl RecordingSink {
    /// 取已记录的调用。
    fn calls(&self) -> Vec<(CueKind, u8)> {
        self.calls
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
}

#[test]
fn start_cue_uses_configured_volume() {
    let config = AppConfig {
        cue_volume: 45,
        ..AppConfig::default()
    };
    let sink = RecordingSink::default();
    media::play_cue_with(&config, CueKind::Start, &sink).expect("提示音路径不应失败");
    assert_eq!(sink.calls(), vec![(CueKind::Start, 45)]);
}

#[test]
fn end_cue_respects_switch() {
    let config = AppConfig {
        cue_end: false,
        ..AppConfig::default()
    };
    let sink = RecordingSink::default();
    media::play_cue_with(&config, CueKind::End, &sink).expect("关闭开关不应报错");
    assert!(sink.calls().is_empty());
}

#[test]
fn zero_volume_stays_silent() {
    let config = AppConfig {
        cue_volume: 0,
        ..AppConfig::default()
    };
    let sink = RecordingSink::default();
    media::play_cue_with(&config, CueKind::Start, &sink).expect("零音量不应报错");
    assert!(sink.calls().is_empty());
}
