//! 跨模块共用的基础类型：标识与时间戳。

use serde::{Deserialize, Serialize};

/// 全局唯一标识，用新类型包裹字符串，避免与其他字符串混用。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Id(pub String);

impl Id {
    /// 用原始字符串构造标识。
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }
}

/// 本地时间戳，单位毫秒（Unix 纪元起算），供调度与提醒排序使用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub i64);
