//! 内容库：锁屏视频与背景图的元数据，以及当前的默认锁屏视频。

use serde::{Deserialize, Serialize};

use crate::domain::model::Id;

/// 内容类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    /// 视频。
    Video,
    /// 背景图。
    Image,
}

/// 一条内容记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryItem {
    /// 内容标识。
    pub id: Id,
    /// 标题，可在详情里修改。
    pub title: String,
    /// 内容类型。
    pub kind: MediaKind,
    /// 内容文件夹内的文件名。
    pub file_name: String,
}

/// 内容库快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    /// 全部内容。
    pub items: Vec<LibraryItem>,
    /// 默认锁屏视频；全局只有一个。
    pub default_lock_video: Option<Id>,
}
