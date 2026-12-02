//! 内容库规则：默认锁屏视频改绑、删除级联、标题与导入校验、按标题搜索，
//! 以及锁屏背景的随机轮换（连续两次不重复）。
//!
//! 对应需求 04 的 5.2 规则清单（R04-01 至 R04-14）。规则函数只读写调用方传入的
//! `Library` 与提醒列表，不做文件 IO；默认视频与三份设置副本的同步由命令层调用
//! `settings::sync_video_id` 完成。

use rand::Rng;

use crate::domain::error::DomainError;
use crate::domain::model::{Id, Library, LibraryItem, LibraryKind, Reminder};
use crate::domain::pick::RANDOM_CONTENT;
use crate::domain::settings::DomainResult;

/// 删除一条内容后的结果，供命令层回写界面与设置副本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteOutcome {
    /// 被删内容的类型，决定界面回到哪个页签。
    pub kind: LibraryKind,
    /// 被删的是否为当前默认锁屏视频。
    pub removed_default_video: bool,
    /// 自动改绑后的默认锁屏视频；没有可用视频时为 `None`。
    pub new_default_video: Option<Id>,
    /// 因删除而改回随机轮换的提醒 id，需求 R04-11 的「自动改用其他内容」。
    pub reset_reminder_ids: Vec<Id>,
}

/// 按 id 查一条内容。
pub fn find<'a>(library: &'a Library, id: &str) -> Option<&'a LibraryItem> {
    library.items.iter().find(|item| item.id == id)
}

/// 当前页签下按搜索词过滤后的内容；只比标题、区分大小写，需求 R04-01 / R04-02。
pub fn visible_items<'a>(
    library: &'a Library,
    kind: LibraryKind,
    query: &str,
) -> Vec<&'a LibraryItem> {
    library
        .items
        .iter()
        .filter(|item| item.kind == kind)
        .filter(|item| query.is_empty() || item.title.contains(query))
        .collect()
}

/// 当前默认锁屏视频；未指定、指向背景图或已被删除时返回 `None`。
pub fn default_video(library: &Library) -> Option<&LibraryItem> {
    let id = library.default_video_id.as_deref()?;
    library
        .items
        .iter()
        .find(|item| item.id == id && item.kind == LibraryKind::Video)
}

/// 把一条视频设为默认锁屏视频，需求 R04-06 / R04-07。
///
/// # Errors
/// 内容不存在返回 `library-not-found`；不是视频返回 `not-a-video`。
pub fn bind_video(library: &mut Library, id: &str) -> DomainResult<Id> {
    let item = find(library, id)
        .ok_or_else(|| DomainError::new("library-not-found", "内容不存在或已被删除"))?;
    if item.kind != LibraryKind::Video {
        return Err(DomainError::new("not-a-video", "只有视频可以设为锁屏视频"));
    }
    library.default_video_id = Some(id.to_string());
    Ok(id.to_string())
}

/// 删除一条内容，并处理默认视频改绑与提醒内容回落。
///
/// - 删除当前默认锁屏视频时，自动改用列表里第一条剩下的视频；没有视频时置空，
///   需求 R04-08。
/// - 被提醒单独指定的视频或背景图被删后，该提醒回落到随机轮换，需求 R04-11。
///
/// # Errors
/// 内容不存在返回 `library-not-found`。
pub fn delete(
    library: &mut Library,
    reminders: &mut [Reminder],
    id: &str,
) -> DomainResult<DeleteOutcome> {
    let kind = find(library, id)
        .map(|item| item.kind)
        .ok_or_else(|| DomainError::new("library-not-found", "内容不存在或已被删除"))?;
    library.items.retain(|item| item.id != id);

    let removed_default_video =
        kind == LibraryKind::Video && library.default_video_id.as_deref() == Some(id);
    let mut new_default_video = None;
    if removed_default_video {
        new_default_video = library
            .items
            .iter()
            .find(|item| item.kind == LibraryKind::Video)
            .map(|item| item.id.clone());
        library.default_video_id = new_default_video.clone();
    }

    let mut reset_reminder_ids = Vec::new();
    for reminder in reminders.iter_mut() {
        let hit = match kind {
            LibraryKind::Video => reminder.content_video == id,
            LibraryKind::Image => reminder.content_bg == id,
        };
        if !hit {
            continue;
        }
        match kind {
            LibraryKind::Video => {
                reminder.show_video = true;
                reminder.content_video = RANDOM_CONTENT.to_string();
            }
            LibraryKind::Image => {
                reminder.content_bg = RANDOM_CONTENT.to_string();
            }
        }
        reset_reminder_ids.push(reminder.id.clone());
    }

    Ok(DeleteOutcome {
        kind,
        removed_default_video,
        new_default_video,
        reset_reminder_ids,
    })
}

/// 改写内容标题，需求 R04-06 / R04-12。
///
/// 标题会去掉首尾空白；需求 04 的 5.1 明确「没有字数限制」，因此不截断。
///
/// # Errors
/// 内容不存在返回 `library-not-found`；标题为空返回 `title-empty`。
pub fn update_title(library: &mut Library, id: &str, title: &str) -> DomainResult<String> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(DomainError::new(
            "title-empty",
            "标题不能为空，已保留原标题",
        ));
    }
    let item = library
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| DomainError::new("library-not-found", "内容不存在或已被删除"))?;
    item.title = trimmed.to_string();
    Ok(item.title.clone())
}

/// 重命名内容：同时改条目 id 与标题，保持「标题 = 文件名」的约定。
///
/// 引用该条目的默认视频 id 一并迁移；提醒里的内容引用由调用方在重扫后校正。
///
/// # Errors
/// 内容不存在返回 `library-not-found`；新名为空返回 `title-empty`；
/// 新 id 与其它条目冲突返回 `duplicate-id`。
pub fn rename_entry(
    library: &mut Library,
    id: &str,
    new_id: &str,
    new_title: &str,
) -> DomainResult<String> {
    let trimmed = new_title.trim();
    if trimmed.is_empty() {
        return Err(DomainError::new("title-empty", "名称不能为空"));
    }
    if library
        .items
        .iter()
        .any(|entry| entry.id == new_id && entry.id != id)
    {
        return Err(DomainError::new("duplicate-id", "已有同名内容"));
    }
    let item = library
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| DomainError::new("library-not-found", "内容不存在或已被删除"))?;
    item.id = new_id.to_string();
    item.title = trimmed.to_string();
    item.alt = trimmed.to_string();
    if library.default_video_id.as_deref() == Some(id) {
        library.default_video_id = Some(new_id.to_string());
    }
    Ok(item.title.clone())
}

/// 导入一条内容：校验后放到列表最前，需求 R04-03。
///
/// # Errors
/// 编号为空返回 `empty-id`；编号重复返回 `duplicate-id`；标题为空返回
/// `title-empty`；视频时长为 0 或背景图缺少文件地址返回 `invalid-import`。
pub fn import(library: &mut Library, mut item: LibraryItem) -> DomainResult<Id> {
    if item.id.trim().is_empty() {
        return Err(DomainError::new("empty-id", "内容缺少编号"));
    }
    if library.items.iter().any(|entry| entry.id == item.id) {
        return Err(DomainError::new("duplicate-id", "内容编号已存在"));
    }
    item.title = item.title.trim().to_string();
    if item.title.is_empty() {
        return Err(DomainError::new("title-empty", "内容标题不能为空"));
    }
    match item.kind {
        LibraryKind::Video if item.duration == 0 => {
            return Err(DomainError::new("invalid-import", "视频时长不能为 0"));
        }
        LibraryKind::Image if item.src.trim().is_empty() => {
            return Err(DomainError::new("invalid-import", "背景图缺少文件地址"));
        }
        _ => {}
    }
    let id = item.id.clone();
    library.items.insert(0, item);
    Ok(id)
}

/// 重扫内容目录后用新清单校正默认锁屏视频。
///
/// 旧默认视频仍在清单里就保留；否则回落到第一条视频，没有视频时置空。
/// 扫描出的 id 是文件名，用户调整文件名后这里保证默认视频不会指向不存在的条目。
pub fn keep_default_video(library: &mut Library, previous: Option<&str>) {
    let still_valid = previous
        .and_then(|id| find(library, id))
        .filter(|item| item.kind == LibraryKind::Video)
        .map(|item| item.id.clone());
    library.default_video_id = still_valid.or_else(|| {
        library
            .items
            .iter()
            .find(|item| item.kind == LibraryKind::Video)
            .map(|item| item.id.clone())
    });
}

/// 全部背景图，随机轮换的候选集。
pub fn backgrounds(library: &Library) -> Vec<&LibraryItem> {
    library
        .items
        .iter()
        .filter(|item| item.kind == LibraryKind::Image)
        .collect()
}

/// 从候选背景图里随机挑一张；候选多于一张时避开 `last`，需求 R04-10。
///
/// 随机源由调用方传入，便于用固定种子复现「连续两次不重复」。
pub fn choose_background<'a, R: Rng>(
    images: &[&'a LibraryItem],
    last: Option<&str>,
    rng: &mut R,
) -> Option<&'a LibraryItem> {
    let count = images.len();
    if count == 0 {
        return None;
    }
    let mut index = rng.random_range(0..count);
    if count > 1 && last == Some(images[index].id.as_str()) {
        index = (index + 1) % count;
    }
    Some(images[index])
}

/// 随机挑一张背景图并返回 id；没有背景图时为 `None`。
pub fn random_background(library: &Library, last: Option<&str>) -> Option<Id> {
    let images = backgrounds(library);
    choose_background(&images, last, &mut rand::rng()).map(|item| item.id.clone())
}
