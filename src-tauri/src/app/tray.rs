//! 系统托盘图标与托盘面板。
//!
//! 托盘是应用的主入口：左键打开设置中心，右键弹出 `tray` 窗口里的自绘面板。
//! 图标右下角画一个状态圆点，面板里的暂停项文字随调度状态切换。这里只负责
//! 图标渲染与面板开关，菜单项的实际行为统一交给
//! [`crate::app::engine::handle_tray_item`]，避免同一套规则在两处各写一遍。

use std::sync::Mutex;

use chrono::Local;
use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::app::state::{AppState, lock};
use crate::app::windows;
use crate::domain::model::{AppConfig, TrayDotState, TrayStyle};
use crate::domain::text;

/// 托盘图标 id，用于取回图标。
pub const TRAY_ID: &str = "main";

/// 圆点直径占图标边长的比例。
const DOT_RATIO: f64 = 0.22;

/// 圆点颜色：常态与护眼。
const DOT_GREEN: [u8; 3] = [0x07, 0xC1, 0x60];

/// 圆点颜色：提醒中。
const DOT_ORANGE: [u8; 3] = [0xE8, 0xA3, 0x3D];

/// 暂停态禁止符号的颜色（红）。
const DOT_FORBID: [u8; 3] = [0xE0, 0x4F, 0x3F];

/// 护眼光环的像素宽度。
const HALO_WIDTH: i32 = 2;

/// 护眼光环的不透明度（0–255）。
const HALO_ALPHA: u8 = 128;

/// 一次渲染与刷新需要的托盘状态，同时用作缓存以便只刷新真正变化的部分。
#[derive(Debug, Clone, PartialEq)]
pub struct TrayVisual {
    /// 图标风格。
    pub style: TrayStyle,
    /// 圆点状态。
    pub dot: TrayDotState,
    /// 是否暂停中，决定暂停项的动词。
    pub paused: bool,
    /// 状态文字，同时用于悬停提示与暂停项。
    pub status: String,
}

impl Default for TrayVisual {
    /// 取不到运行状态时退回默认设置，保证托盘仍然可用。
    fn default() -> Self {
        Self {
            style: AppConfig::default().tray_style,
            dot: TrayDotState::Normal,
            paused: false,
            status: "运行中".to_string(),
        }
    }
}

/// 建立托盘：图标、菜单、左键打开设置中心，右键弹出托盘面板。
///
/// 右键不再使用系统原生菜单：系统菜单无法定制外观，改为打开 `tray` 窗口里
/// 自绘的面板，样式与其它窗口一致（参考 WPS 的托盘右键面板）。
///
/// # Errors
/// 图标或菜单构建失败时原样返回 Tauri 的错误。
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let visual = visual(app);
    let mut builder = TrayIconBuilder::<Wry>::with_id(TRAY_ID)
        .tooltip(tooltip(&visual.status))
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => windows::show_main(tray.app_handle(), "settings"),
            TrayIconEvent::Click {
                button: MouseButton::Right,
                button_state: MouseButtonState::Up,
                ..
            } => windows::toggle_tray_panel(tray.app_handle()),
            _ => {}
        });
    if let Some(icon) = render_icon(app, visual.dot) {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

/// 刷新图标圆点与悬停提示；状态未变时直接返回。
///
/// 状态锁只在比较与更新缓存时短暂持有，`set_icon` 在释放锁之后调用，
/// 避免持有全局状态锁时进入 Tauri 的窗口与消息循环。
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        eprintln!("[tray] 托盘图标尚未建立，跳过本次刷新");
        return;
    };
    let Some((visual, icon_changed, tooltip_changed)) = take_change(app) else {
        return;
    };
    if icon_changed
        && let Some(icon) = render_icon(app, visual.dot)
        && let Err(err) = tray.set_icon(Some(icon))
    {
        eprintln!("[tray] 更新图标失败：{err}");
    }
    if tooltip_changed
        && let Err(err) = tray.set_tooltip(Some(tooltip(&visual.status)))
    {
        eprintln!("[tray] 更新悬停提示失败：{err}");
    }
}

/// 比较当前托盘状态与缓存，返回状态本身以及图标、提示是否需要重建。
///
/// # Returns
/// 状态与缓存相同（无需刷新）时为 `None`；否则把新状态写回缓存并返回。
fn take_change(app: &AppHandle) -> Option<(TrayVisual, bool, bool)> {
    let manager = app.try_state::<Mutex<AppState>>()?;
    let now = Local::now().timestamp_millis();
    let mut guard = lock(&manager);
    let next = visual_of(&guard, now);
    let previous = guard.last_tray.clone();
    if previous.as_ref() == Some(&next) {
        return None;
    }
    let icon_changed = previous
        .as_ref()
        .is_none_or(|last| last.dot != next.dot || last.style != next.style);
    let tooltip_changed = previous
        .as_ref()
        .is_none_or(|last| last.status != next.status || last.paused != next.paused);
    guard.last_tray = Some(next.clone());
    Some((next, icon_changed, tooltip_changed))
}

/// 读取当前托盘状态；状态锁拿不到时退回默认设置，不 panic。
fn visual(app: &AppHandle) -> TrayVisual {
    let Some(state) = app.try_state::<Mutex<AppState>>() else {
        return TrayVisual::default();
    };
    let now = Local::now().timestamp_millis();
    let guard = lock(&state);
    visual_of(&guard, now)
}

/// 由运行状态计算托盘视觉；纯计算，不做任何窗口调用。
fn visual_of(state: &AppState, now: i64) -> TrayVisual {
    let config = state
        .store
        .data()
        .map(|data| data.config_applied.clone())
        .unwrap_or_default();
    let view = state.scheduler.view(&config, now);
    let dot = text::dot_state(
        state.session.is_locked(),
        view.paused,
        state.session.is_card_open(),
    );
    TrayVisual {
        style: config.tray_style,
        dot,
        paused: view.paused,
        status: view.pause_status_text,
    }
}

/// 悬停提示。
fn tooltip(status: &str) -> String {
    format!("简颉 · {status}")
}


/// 生成带状态圆点的新图标；应用没有默认图标时返回 `None`。
///
/// 暂停时整体灰化图标，恢复后回到彩色：颜色与样式随提醒开关状态变化。
fn render_icon(app: &AppHandle, dot: TrayDotState) -> Option<Image<'static>> {
    let base = app.default_window_icon()?;
    let width = base.width();
    let height = base.height();
    let mut rgba = base.rgba().to_vec();
    if dot == TrayDotState::Paused {
        to_gray(&mut rgba);
    }
    draw_dot(&mut rgba, width, height, dot);
    Some(Image::new_owned(rgba, width, height))
}

/// 把 RGB 三个通道压成亮度，保留 alpha。
fn to_gray(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let gray = (0.299 * f64::from(px[0]) + 0.587 * f64::from(px[1]) + 0.114 * f64::from(px[2]))
            .round() as u8;
        px[0] = gray;
        px[1] = gray;
        px[2] = gray;
    }
}

/// 在图标右下角画状态标记；护眼态圆点带光晕，暂停态画禁止符号（红圈+斜杠）。
fn draw_dot(rgba: &mut [u8], width: u32, height: u32, dot: TrayDotState) {
    let side = width.min(height) as i32;
    if side <= 0 {
        return;
    }
    let diameter = ((f64::from(side) * DOT_RATIO).round() as i32).max(1);
    let radius = (diameter / 2).max(1);
    let offset = diameter / 2 + diameter / 3;
    let cx = width as i32 - offset;
    let cy = height as i32 - offset;
    let (color, halo) = match dot {
        TrayDotState::Normal => (DOT_GREEN, false),
        TrayDotState::Reminding => (DOT_ORANGE, false),
        TrayDotState::Paused => (DOT_FORBID, false),
        TrayDotState::Eyecare => (DOT_GREEN, true),
    };
    let outer = if halo { radius + HALO_WIDTH } else { radius };
    let outer_sq = outer * outer;
    let inner_sq = radius * radius;
    // 禁止符号的斜杠：45 度线段，线宽随半径缩放。
    let slash_half = radius / 3;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let dx = x - cx;
            let dy = y - cy;
            let distance = dx * dx + dy * dy;
            if distance > outer_sq {
                continue;
            }
            let mut alpha = None;
            if distance <= inner_sq {
                // 暂停态在圆内沿对角线画一条斜杠，其余透明（露出灰化底图）。
                if dot == TrayDotState::Paused {
                    let cross = (dx + dy).abs();
                    if cross <= slash_half {
                        alpha = Some(255u8);
                    }
                } else {
                    alpha = Some(255u8);
                }
            } else if halo {
                alpha = Some(HALO_ALPHA);
            }
            if let Some(a) = alpha {
                let index = ((y as u32 * width + x as u32) * 4) as usize;
                if index + 3 < rgba.len() {
                    paint(&mut rgba[index..index + 4], color, a);
                }
            }
        }
    }
}

/// 直写一个像素的 RGBA，alpha 直接覆盖。
fn paint(px: &mut [u8], color: [u8; 3], alpha: u8) {
    px[0] = color[0];
    px[1] = color[1];
    px[2] = color[2];
    px[3] = alpha;
}
