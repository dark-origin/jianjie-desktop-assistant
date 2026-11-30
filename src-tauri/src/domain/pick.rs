//! 内容挑选：到点时按提醒规则挑视频与背景图。
//!
//! 规则照搬前端 `src/mock/scheduler.ts` 的 `pickContent()`：视频优先取提醒指定的 id，
//! 回落到设置里的默认锁屏视频，再回落到第一条视频；背景未指定时随机挑一张，
//! 并在有多个候选时避开上一次的随机结果。本模块只是纯函数，随机源来自 `rand`，
//! 不读系统时钟、不依赖 tauri。

use rand::Rng;

use super::model::{AppConfig, Library, LibraryItem, LibraryKind, LockMode, Reminder};

/// 内容选择的特殊值：随机轮换。
pub const RANDOM_CONTENT: &str = "random";
/// 内容选择的特殊值：不显示视频。
pub const NO_VIDEO: &str = "none";

/// 一次到点选中的内容。
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    /// 展示形态。
    pub mode: LockMode,
    /// 选中的视频，背景图模式为 None。
    pub video: Option<LibraryItem>,
    /// 选中的背景图。
    pub bg: Option<LibraryItem>,
}

/// 按提醒规则挑内容。
///
/// 参数 `last_random_bg` 是上一次随机到的背景 id，用于避开连续重复。
///
/// 副作用：返回新的「上次随机背景 id」，调用方负责写回调度运行时。
///
/// # 返回值
///
/// 第一项是选中的形态与内容；第二项是写回用的上次随机背景 id，
/// 本次没有随机挑选时为调用方传入的原值。
pub fn pick_content(
    reminder: &Reminder,
    config: &AppConfig,
    library: &Library,
    last_random_bg: Option<&str>,
) -> (Picked, Option<String>) {
    let videos: Vec<&LibraryItem> = library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Video)
        .collect();
    let images: Vec<&LibraryItem> = library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Image)
        .collect();

    let video = pick_video(reminder, config, &videos);
    let explicit_bg = pick_explicit_bg(reminder, &images);
    let mut next_last = last_random_bg.map(str::to_string);
    let bg = match explicit_bg {
        Some(item) => Some(item),
        None => match random_image(&images, last_random_bg) {
            Some(item) => {
                next_last = Some(item.id.clone());
                Some(item)
            }
            None => None,
        },
    };

    let mode = if video.is_some() {
        LockMode::Video
    } else {
        LockMode::Image
    };
    (
        Picked {
            mode,
            video: video.cloned(),
            bg: bg.cloned(),
        },
        next_last,
    )
}

/// 挑视频：不显示视频或指定为 `none` 时返回 None；否则按指定 id、默认视频、第一条的顺序回落。
fn pick_video<'a>(
    reminder: &Reminder,
    config: &AppConfig,
    videos: &[&'a LibraryItem],
) -> Option<&'a LibraryItem> {
    if !reminder.show_video || reminder.content_video == NO_VIDEO {
        return None;
    }
    if !reminder.content_video.is_empty()
        && reminder.content_video != RANDOM_CONTENT
        && let Some(item) = videos
            .iter()
            .copied()
            .find(|item| item.id == reminder.content_video)
    {
        return Some(item);
    }
    if !config.video_id.is_empty()
        && let Some(item) = videos
            .iter()
            .copied()
            .find(|item| item.id == config.video_id)
    {
        return Some(item);
    }
    videos.first().copied()
}

/// 挑指定的背景图：未指定、`random` 或 `none` 时返回 None，交给随机挑选。
fn pick_explicit_bg<'a>(
    reminder: &Reminder,
    images: &[&'a LibraryItem],
) -> Option<&'a LibraryItem> {
    let wanted = reminder.content_bg.as_str();
    if wanted.is_empty() || wanted == RANDOM_CONTENT || wanted == NO_VIDEO {
        return None;
    }
    images.iter().copied().find(|item| item.id == wanted)
}

/// 随机挑一张背景图；候选多于一张时避开 `last_random_bg`，没有候选时返回 None。
fn random_image<'a>(
    images: &[&'a LibraryItem],
    last_random_bg: Option<&str>,
) -> Option<&'a LibraryItem> {
    let count = images.len();
    if count == 0 {
        return None;
    }
    let mut index = rand::rng().random_range(0..count);
    if count > 1 && last_random_bg == Some(images[index].id.as_str()) {
        index = (index + 1) % count;
    }
    Some(images[index])
}
