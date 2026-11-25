//! 设置：承载用户偏好的唯一结构。

use serde::{Deserialize, Serialize};

/// 配色方案。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    /// 浅色。
    Light,
    /// 深色。
    Dark,
    /// 跟随系统。
    System,
}

/// 弹窗在屏幕上的停靠位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopupPosition {
    /// 左上。
    TopLeft,
    /// 右上。
    TopRight,
    /// 右下。
    BottomRight,
    /// 左下。
    BottomLeft,
    /// 屏幕中央。
    Center,
}

/// 全部用户设置的快照，字段按设置中心的分组组织。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// 配色方案。
    pub theme: ThemeMode,
    /// 一次健康锁屏的休息时长，单位分钟（1–180）。
    pub rest_minutes: u32,
    /// 提示音音量，0–100，0 表示静音。
    pub cue_volume: u8,
    /// 弹窗停靠位置。
    pub popup_position: PopupPosition,
}

impl Default for Settings {
    /// 出厂默认值：浅色、20 分钟、音量 60、右下角弹窗。
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            rest_minutes: 20,
            cue_volume: 60,
            popup_position: PopupPosition::BottomRight,
        }
    }
}
