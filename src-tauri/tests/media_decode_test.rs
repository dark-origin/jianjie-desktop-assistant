//! 背景音乐解码：系统播放器只接受 WAV，导入的 OGG/MP3 必须先解码成 WAV。

use std::path::Path;

use jianjie_desktop_assistant_lib::app::media;

/// 解码真实 OGG 声源，返回的 WAV 必须存在且带合法 RIFF/WAVE 头。
#[test]
fn imported_ogg_decodes_to_playable_wav() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("仓库根目录")
        .join("data/audio/夏日大雨_22秒.ogg");
    assert!(source.is_file(), "测试声源应存在：{}", source.display());

    let wav = media::playable_wav(&source).expect("真实 OGG 应能解码");
    let bytes = std::fs::read(&wav).expect("应能读取解码结果");
    assert!(bytes.len() > 44, "解码结果不应为空");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
}
