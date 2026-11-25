//! 简颉桌面助手核心库。
//!
//! 分层约定：
//! - [`domain`]：纯业务逻辑，禁止依赖 Tauri，可以单独测试；
//! - [`app`]：Tauri 壳层，负责命令注册、托盘、热键、事件与媒体；
//! - [`repo`]：状态落盘，负责 JSON 文件的原子读写。

pub mod app;
pub mod domain;
pub mod repo;

/// 构建并启动桌面应用。
///
/// 命令注册在 [`app::build`] 中完成；`generate_context!` 需要放在本 crate，
/// 才能读到 `tauri.conf.json` 与图标资源。
///
/// # Panics
///
/// 应用初始化失败时 panic，错误信息为「Tauri 应用启动失败」。
pub fn run() {
    app::build()
        .run(tauri::generate_context!())
        .expect("Tauri 应用启动失败");
}
