//! 窗口管理：主窗口的显示与隐藏、卡片窗口的定位、锁屏的铺满与置顶。
//!
//! 所有坐标都换算成逻辑像素（工作区物理像素除以缩放比），与前端 CSS 尺寸同单位。
//! 定位规则照搬原型 `src/styles/corner.css`：右下与左下距边 18、距下 66，
//! 右上与左上距边 18、距上 18，居中则正中。

use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};

use crate::domain::model::{PopupPosition, SessionForm, WindowState};

/// 主窗口标识。
pub const MAIN_LABELS: [&str; 3] = ["today", "settings", "board"];

/// 卡片窗口标识。
pub const CARD_LABELS: [&str; 2] = ["prelock", "popup"];

/// 锁屏窗口标识。
pub const LOCK_LABEL: &str = "lock";

/// 提示条窗口标识。
pub const TOAST_LABEL: &str = "toast";

/// 视频弹窗窗口标识。
///
/// 视频弹窗是铺满整个工作区的全屏浮层（`.vmodal { position: fixed; inset: 0 }`），
/// 不能挂在 372px 宽的 `popup` 卡片窗口里，因此单独开一个窗口。
pub const VIDEO_LABEL: &str = "video";

/// 托盘面板窗口标识。
pub const TRAY_LABEL: &str = "tray";

/// 距屏幕边缘的边距（逻辑像素）。
const EDGE: f64 = 18.0;

/// 托盘面板窗口与面板本身同尺寸，避免面板周围留透明空隙。
const TRAY_PANEL_W: f64 = 248.0;
const TRAY_PANEL_H: f64 = 304.0;

/// 距屏幕底部的额外抬高：原型的任务栏高度减 8。
const BOTTOM_OFFSET: f64 = 66.0;

/// 卡片与提示条之间的间距。
const STACK_GAP: f64 = 10.0;

/// 屏幕工作区（逻辑像素）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// 左上角横坐标。
    pub x: f64,
    /// 左上角纵坐标。
    pub y: f64,
    /// 宽。
    pub w: f64,
    /// 高。
    pub h: f64,
}

impl Rect {
    /// 右下角横坐标。
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// 下边缘纵坐标。
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// 取主屏工作区；取不到时返回 `None`，调用方跳过本次开窗。
pub fn work_area(app: &AppHandle) -> Option<Rect> {
    primary_rect(app, false)
}

/// 取主屏整块屏幕（含系统任务栏），供锁屏铺满；取不到时返回 `None`。
fn screen_area(app: &AppHandle) -> Option<Rect> {
    primary_rect(app, true)
}

/// 读取主屏矩形，`full_screen` 为真时取整块屏幕，否则取工作区（扣除任务栏）。
///
/// 两种矩形都是物理像素除以缩放比得到的逻辑像素，与前端 CSS 尺寸同单位。
fn primary_rect(app: &AppHandle, full_screen: bool) -> Option<Rect> {
    let window = app.get_webview_window(MAIN_LABELS[0])?;
    let monitor = match window.primary_monitor() {
        Ok(Some(monitor)) => monitor,
        Ok(None) => {
            eprintln!("[windows] 没有找到主屏，无法计算窗口位置");
            return None;
        }
        Err(err) => {
            eprintln!("[windows] 读取主屏失败：{err}");
            return None;
        }
    };
    let scale = monitor.scale_factor();
    let (x, y, w, h) = if full_screen {
        let origin = monitor.position();
        let size = monitor.size();
        (origin.x, origin.y, size.width, size.height)
    } else {
        let area = monitor.work_area();
        (
            area.position.x,
            area.position.y,
            area.size.width,
            area.size.height,
        )
    };
    Some(Rect {
        x: f64::from(x) / scale,
        y: f64::from(y) / scale,
        w: f64::from(w) / scale,
        h: f64::from(h) / scale,
    })
}

/// 按落点算一个方块的左上角。
fn anchor(area: Rect, position: PopupPosition, size: (f64, f64)) -> (f64, f64) {
    let (w, h) = size;
    match position {
        PopupPosition::BottomRight => (area.right() - EDGE - w, area.bottom() - BOTTOM_OFFSET - h),
        PopupPosition::BottomLeft => (area.x + EDGE, area.bottom() - BOTTOM_OFFSET - h),
        PopupPosition::TopRight => (area.right() - EDGE - w, area.y + EDGE),
        PopupPosition::TopLeft => (area.x + EDGE, area.y + EDGE),
        PopupPosition::Center => ((area.w - w) / 2.0 + area.x, (area.h - h) / 2.0 + area.y),
    }
}

/// 显示并聚焦一个主窗口。
pub fn show_main(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        eprintln!("[windows] 找不到窗口：{label}");
        return;
    };
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示窗口失败 {label}：{err}");
        return;
    }
    if let Err(err) = window.unminimize() {
        eprintln!("[windows] 取消最小化失败 {label}：{err}");
    }
    if let Err(err) = window.set_focus() {
        eprintln!("[windows] 聚焦窗口失败 {label}：{err}");
    }
}

/// 隐藏一个窗口。
pub fn hide_window(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(err) = window.hide() {
        eprintln!("[windows] 隐藏窗口失败 {label}：{err}");
    }
}

/// 切换托盘面板：已显示则收起，否则在鼠标附近弹出并贴齐工作区底边。
///
/// 窗口底边直接对齐工作区底边（任务栏上沿），不额外留垂直间距；
/// 横向仍按鼠标位置定位，并限制在工作区内。
pub fn toggle_tray_panel(app: &AppHandle) {
    let Some(window) = app.get_webview_window(TRAY_LABEL) else {
        eprintln!("[windows] 找不到托盘面板窗口");
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    if visible {
        hide_window(app, TRAY_LABEL);
        return;
    }
    if let Some(area) = work_area(app) {
        let size = (TRAY_PANEL_W, TRAY_PANEL_H);
        let cursor = app.cursor_position().ok();
        let scale = window.scale_factor().unwrap_or(1.0);
        let cx = cursor
            .map(|at| at.x / scale)
            .unwrap_or(area.right() - EDGE);
        // 横向贴近鼠标；纵向底边与工作区底边重合，避免和任务栏之间留缝。
        let x = (cx - 12.0).clamp(area.x, area.right() - size.0);
        let y = area.bottom() - size.1;
        if let Err(err) = window.set_size(LogicalSize::new(size.0, size.1)) {
            eprintln!("[windows] 设置托盘面板尺寸失败：{err}");
        }
        if let Err(err) = window.set_position(LogicalPosition::new(x, y)) {
            eprintln!("[windows] 设置托盘面板位置失败：{err}");
        }
    }
    if let Err(err) = window.set_always_on_top(true) {
        eprintln!("[windows] 托盘面板置顶失败：{err}");
    }
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示托盘面板失败：{err}");
    }
    if let Err(err) = window.set_focus() {
        eprintln!("[windows] 聚焦托盘面板失败：{err}");
    }
}

/// 切换最大化，返回切换后的状态。
pub fn toggle_maximize(window: &WebviewWindow) -> bool {
    let maximized = window.is_maximized().unwrap_or(false);
    let result = if maximized {
        window.unmaximize()
    } else {
        window.maximize()
    };
    if let Err(err) = result {
        eprintln!("[windows] 切换最大化失败：{err}");
    }
    !maximized
}

/// 把卡片窗口摆到落点并显示。
///
/// 整屏形态铺满工作区并聚焦；角落形态按落点定位，且不抢焦点。
pub fn show_card(
    app: &AppHandle,
    label: &str,
    form: SessionForm,
    position: PopupPosition,
    size: (f64, f64),
) {
    let Some(window) = app.get_webview_window(label) else {
        eprintln!("[windows] 找不到卡片窗口：{label}");
        return;
    };
    let Some(area) = work_area(app) else {
        return;
    };
    if form == SessionForm::Fullscreen {
        place(&window, area, (area.w, area.h), None);
        if let Err(err) = window.set_focusable(true) {
            eprintln!("[windows] 设置可聚焦失败：{err}");
        }
        if let Err(err) = window.set_always_on_top(true) {
            eprintln!("[windows] 置顶失败：{err}");
        }
        if let Err(err) = window.show() {
            eprintln!("[windows] 显示整屏页失败：{err}");
        }
        if let Err(err) = window.set_focus() {
            eprintln!("[windows] 聚焦整屏页失败：{err}");
        }
        return;
    }

    place(&window, area, size, Some(position));
    if let Err(err) = window.set_focusable(false) {
        eprintln!("[windows] 设置不可聚焦失败：{err}");
    }
    if let Err(err) = window.set_always_on_top(true) {
        eprintln!("[windows] 置顶失败：{err}");
    }
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示卡片失败：{err}");
    }
}

/// 设置窗口尺寸与位置；`position` 为 `None` 时贴工作区左上角（整屏形态）。
fn place(window: &WebviewWindow, area: Rect, size: (f64, f64), position: Option<PopupPosition>) {
    if let Err(err) = window.set_size(LogicalSize::new(size.0, size.1)) {
        eprintln!("[windows] 设置尺寸失败：{err}");
    }
    let (x, y) = match position {
        Some(at) => anchor(area, at, size),
        None => (area.x, area.y),
    };
    if let Err(err) = window.set_position(LogicalPosition::new(x, y)) {
        eprintln!("[windows] 设置位置失败：{err}");
    }
}

/// 按落点把卡片窗口定位（角落形态专用）。
pub fn place_corner(app: &AppHandle, label: &str, position: PopupPosition, size: (f64, f64)) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let Some(area) = work_area(app) else {
        return;
    };
    if let Err(err) = window.set_size(LogicalSize::new(size.0, size.1)) {
        eprintln!("[windows] 设置卡片尺寸失败：{err}");
        return;
    }
    let (x, y) = anchor(area, position, size);
    if let Err(err) = window.set_position(LogicalPosition::new(x, y)) {
        eprintln!("[windows] 设置卡片位置失败：{err}");
    }
}

/// 显示锁屏：铺满整块主屏（含系统任务栏）、置顶、聚焦。
///
/// 优先用系统级全屏（覆盖任务栏且位置准确）；取不到主屏时退回最大化，
/// 至少保证窗口可见。窗口需允许 resize，否则全屏态设置不生效。
pub fn show_lock(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LOCK_LABEL) else {
        eprintln!("[windows] 找不到锁屏窗口");
        return;
    };
    let on_primary = screen_area(app).is_some();
    if let Err(err) = window.set_fullscreen(on_primary) {
        eprintln!("[windows] 锁屏切换全屏失败：{err}");
    }
    if !on_primary {
        eprintln!("[windows] 取不到主屏，锁屏退回最大化");
        if let Err(err) = window.maximize() {
            eprintln!("[windows] 锁屏最大化失败：{err}");
        }
    }
    if let Err(err) = window.set_always_on_top(true) {
        eprintln!("[windows] 锁屏置顶失败：{err}");
    }
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示锁屏失败：{err}");
    }
    if let Err(err) = window.set_focus() {
        eprintln!("[windows] 锁屏聚焦失败：{err}");
    }
}

/// 显示视频弹窗窗口：铺满主屏工作区、置顶、聚焦。
///
/// 视频弹窗在视觉上是盖住整个桌面的浮层，所以窗口本身也必须和屏幕一样大；
/// 卡片弹窗窗口只有 372px 宽，无法承载这层浮层。
pub fn show_video_modal(app: &AppHandle) {
    let Some(window) = app.get_webview_window(VIDEO_LABEL) else {
        eprintln!("[windows] 找不到视频弹窗窗口");
        return;
    };
    let Some(area) = work_area(app) else {
        return;
    };
    if let Err(err) = window.set_size(LogicalSize::new(area.w, area.h)) {
        eprintln!("[windows] 设置视频弹窗尺寸失败：{err}");
    }
    if let Err(err) = window.set_position(LogicalPosition::new(area.x, area.y)) {
        eprintln!("[windows] 设置视频弹窗位置失败：{err}");
    }
    if let Err(err) = window.set_always_on_top(true) {
        eprintln!("[windows] 视频弹窗置顶失败：{err}");
    }
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示视频弹窗失败：{err}");
    }
    if let Err(err) = window.set_focus() {
        eprintln!("[windows] 聚焦视频弹窗失败：{err}");
    }
}

/// 隐藏视频弹窗窗口。
pub fn hide_video_modal(app: &AppHandle) {
    hide_window(app, VIDEO_LABEL);
}

/// 把提示条窗口摆到卡片旁边。
///
/// 右下与左下贴在卡片上方，右上与左上贴在卡片下方，居中跟在卡片底边下方；
/// 没有卡片时按落点独立定位。
pub fn show_toasts(app: &AppHandle, position: PopupPosition, size: (f64, f64), card: Option<Rect>) {
    let Some(window) = app.get_webview_window(TOAST_LABEL) else {
        return;
    };
    let Some(area) = work_area(app) else {
        return;
    };
    if let Err(err) = window.set_size(LogicalSize::new(size.0, size.1)) {
        eprintln!("[windows] 设置提示条尺寸失败：{err}");
        return;
    }
    let (x, y) = match (position, card) {
        (PopupPosition::BottomRight | PopupPosition::BottomLeft, Some(rect)) => {
            (rect.x, rect.y - STACK_GAP - size.1)
        }
        (_, Some(rect)) => (rect.x, rect.bottom() + STACK_GAP),
        (_, None) => anchor(area, position, size),
    };
    if let Err(err) = window.set_position(LogicalPosition::new(x, y)) {
        eprintln!("[windows] 设置提示条位置失败：{err}");
    }
    if let Err(err) = window.set_always_on_top(true) {
        eprintln!("[windows] 提示条置顶失败：{err}");
    }
    if let Err(err) = window.show() {
        eprintln!("[windows] 显示提示条失败：{err}");
    }
}

/// 读取卡片窗口当前占用的矩形，供提示条避让。
pub fn card_rect(app: &AppHandle, label: &str) -> Option<Rect> {
    let window = app.get_webview_window(label)?;
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    let scale = window.scale_factor().ok()?;
    Some(Rect {
        x: f64::from(position.x) / scale,
        y: f64::from(position.y) / scale,
        w: f64::from(size.width) / scale,
        h: f64::from(size.height) / scale,
    })
}

/// 读取某个窗口的状态，供真机用例断言。
pub fn window_state(app: &AppHandle, label: &str) -> Option<WindowState> {
    let window = app.get_webview_window(label)?;
    let visible = window.is_visible().unwrap_or(false);
    let focused = window.is_focused().unwrap_or(false);
    let maximized = window.is_maximized().unwrap_or(false);
    let position = window.outer_position().ok();
    let size = window.outer_size().ok();
    let scale = window.scale_factor().unwrap_or(1.0);
    Some(WindowState {
        visible,
        focused,
        maximized,
        position: position
            .map(|at| {
                [
                    (f64::from(at.x) / scale).round() as i32,
                    (f64::from(at.y) / scale).round() as i32,
                ]
            })
            .unwrap_or([0, 0]),
        size: size
            .map(|value| {
                [
                    (f64::from(value.width) / scale).round() as u32,
                    (f64::from(value.height) / scale).round() as u32,
                ]
            })
            .unwrap_or([0, 0]),
    })
}
