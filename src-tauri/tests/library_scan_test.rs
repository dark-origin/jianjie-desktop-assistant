//! 内容目录扫描：清单结构、时长解析、封面缓存与三类降级。
//!
//! 全部用例都在 `CARGO_TARGET_TMPDIR` 下的独立目录读写真实文件，不依赖本机内容目录。

use std::fs;
use std::path::{Path, PathBuf};

use jianjie_desktop_assistant_lib::app::library_scan::{
    ScannedItem, build_library, render_cover, scan_entries,
};
use jianjie_desktop_assistant_lib::domain::model::LibraryKind;

/// 1×1 的合法 PNG，用来验证图片条目与缩略图缓存。
const TINY_PNG: [u8; 70] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xFC, 0xCF, 0xC0, 0x50,
    0x0F, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// 每个用例一个独立目录：同一用例重复运行时先清空。
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("library-scan-test")
        .join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("清理旧测试目录");
    }
    fs::create_dir_all(&dir).expect("建立测试目录");
    dir
}

/// 顶层 box 头：32 位长度 + 4 字节类型。
fn box_bytes(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + payload.len());
    bytes.extend_from_slice(&(payload.len() as u32 + 8).to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(payload);
    bytes
}

/// 手工构造只含 `moov/mvhd` 的 MP4：`timescale=1000`、`duration=5000`，即 5 秒。
///
/// 媒体数据是无效的，但体积与容器头足够让扫描读出时长；缩略图不参与断言。
fn minimal_mp4() -> Vec<u8> {
    let mut mvhd = Vec::new();
    mvhd.extend_from_slice(&[0, 0, 0, 0]); // version 0 + flags
    mvhd.extend_from_slice(&0u32.to_be_bytes()); // creation
    mvhd.extend_from_slice(&0u32.to_be_bytes()); // modification
    mvhd.extend_from_slice(&1000u32.to_be_bytes()); // timescale
    mvhd.extend_from_slice(&5000u32.to_be_bytes()); // duration
    let moov = box_bytes(b"moov", &box_bytes(b"mvhd", &mvhd));
    box_bytes(b"ftyp", b"isom\0\0\0\0isommp41")
        .into_iter()
        .chain(moov)
        .collect()
}

#[test]
fn scan_lists_videos_and_images_with_duration_and_sidecar_cover() {
    let dir = temp_dir("listing");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");
    fs::write(dir.join("clip.mp4"), minimal_mp4()).expect("写入 MP4");
    fs::write(dir.join("clip.jpg"), TINY_PNG).expect("写入同名封面");
    fs::write(dir.join("photo.png"), TINY_PNG).expect("写入图片");

    let items = scan_entries(&dir, &covers);

    assert_eq!(items.len(), 2, "同名封面的 jpg 不应单独成为图片条目");
    let clip = items
        .iter()
        .find(|item| item.id == "clip")
        .expect("视频条目应存在");
    assert_eq!(clip.kind, LibraryKind::Video);
    assert_eq!(clip.title, "clip");
    assert_eq!(clip.duration, 5, "mvhd 的 5000/1000 应解析为 5 秒");
    assert_eq!(
        clip.cover.as_deref(),
        Some(dir.join("clip.jpg").as_path()),
        "同目录同名图片应优先作为封面"
    );
    assert_eq!(clip.path, dir.join("clip.mp4"));

    let photo = items
        .iter()
        .find(|item| item.id == "photo")
        .expect("图片条目应存在");
    assert_eq!(photo.kind, LibraryKind::Image);
    assert_eq!(photo.duration, 0);
    assert_eq!(
        photo.cover.as_deref(),
        Some(dir.join("photo.png").as_path()),
        "图片条目的封面是文件本身"
    );
}

#[test]
fn corrupt_video_is_listed_with_zero_duration() {
    let dir = temp_dir("corrupt");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");
    fs::write(dir.join("broken.mp4"), b"not a real mp4 container").expect("写入损坏视频");

    let items = scan_entries(&dir, &covers);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, LibraryKind::Video);
    assert_eq!(items[0].duration, 0, "解析失败按无时长处理");
}

#[test]
fn missing_and_empty_dirs_scan_to_empty_list() {
    let dir = temp_dir("degrade");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");

    let missing = scan_entries(&dir.join("not-exists"), &covers);
    assert!(missing.is_empty(), "目录不存在时应降级为空清单");

    let empty = scan_entries(&dir, &covers);
    assert!(empty.is_empty(), "空目录应返回空清单");
}

#[test]
fn unsupported_extensions_are_ignored() {
    let dir = temp_dir("extensions");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");
    fs::write(dir.join("notes.txt"), b"hello").expect("写入无关文件");
    fs::write(dir.join("song.mp3"), b"noise").expect("写入无关文件");

    assert!(scan_entries(&dir, &covers).is_empty());
}

#[test]
fn render_cover_caches_png_for_shell_thumbnail() {
    let dir = temp_dir("cover");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");
    let source = dir.join("photo.png");
    fs::write(&source, TINY_PNG).expect("写入图片");
    let target = covers.join("photo.png");

    let rendered = render_cover(&source, &target);

    assert!(rendered, "Shell 缩略图应当能处理合法图片");
    let bytes = fs::read(&target).expect("封面应写盘");
    assert!(
        bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        "缓存文件应是 PNG，实际头：{:?}",
        &bytes[..bytes.len().min(4)]
    );
}

#[test]
fn ebml_duration_reads_segment_info() {
    let dir = temp_dir("webm");
    let covers = dir.join("covers");
    fs::create_dir_all(&covers).expect("建立封面目录");
    fs::write(dir.join("clip.webm"), minimal_webm()).expect("写入 WebM");

    let items = scan_entries(&dir, &covers);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, LibraryKind::Video);
    assert_eq!(items[0].duration, 3, "2500 × 1ms 应取整为 3 秒");
}

/// EBML 长度编码：值 < 0x80 用单字节，否则用两字节。
fn ebml_size(value: usize) -> Vec<u8> {
    if value < 0x80 {
        vec![0x80 | value as u8]
    } else {
        vec![0x40 | (value >> 8) as u8, (value & 0xFF) as u8]
    }
}

/// EBML 元素：id 字节 + 长度 + 载荷。
fn ebml_element(id: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut bytes = id.to_vec();
    bytes.extend_from_slice(&ebml_size(payload.len()));
    bytes.extend_from_slice(payload);
    bytes
}

/// 手工构造只含 `Segment/Info` 的 WebM：`TimecodeScale=1ms`、`Duration=2500`。
fn minimal_webm() -> Vec<u8> {
    let scale = ebml_element(&[0x2A, 0xD7, 0xB1], &[0x0F, 0x42, 0x40]);
    let duration = ebml_element(&[0x44, 0x89], &2500f64.to_be_bytes());
    let mut info_payload = scale;
    info_payload.extend_from_slice(&duration);
    let info = ebml_element(&[0x15, 0x49, 0xA9, 0x66], &info_payload);
    ebml_element(&[0x18, 0x53, 0x80, 0x67], &info)
}

#[test]
fn build_library_maps_entries_to_items_with_urls() {
    let dir = temp_dir("build");
    let entries = vec![
        ScannedItem {
            id: "clip".to_string(),
            kind: LibraryKind::Video,
            title: "clip".to_string(),
            path: dir.join("clip.mp4"),
            cover: Some(dir.join("clip.jpg")),
            duration: 5,
        },
        ScannedItem {
            id: "photo".to_string(),
            kind: LibraryKind::Image,
            title: "photo".to_string(),
            path: dir.join("photo.png"),
            cover: Some(dir.join("photo.png")),
            duration: 0,
        },
    ];

    let library = build_library(&entries, |path| {
        Some(format!("asset://local/{}", file_name(path)))
    });

    assert_eq!(library.items.len(), 2);
    assert_eq!(library.items[0].src, "asset://local/clip.mp4");
    assert_eq!(library.items[0].cover, "asset://local/clip.jpg");
    assert_eq!(library.items[0].duration, 5);
    assert_eq!(library.items[1].src, "asset://local/photo.png");
    assert_eq!(library.items[1].cover, "asset://local/photo.png");
    assert_eq!(library.default_video_id, None);
}

/// 取文件名文本，测试里只需要区分两个条目。
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}
