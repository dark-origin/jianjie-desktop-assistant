//! 简颉桌面助手核心库。
//!
//! 分层约定：
//! - [`domain`]：纯业务逻辑，禁止依赖 Tauri，可以单独测试；
//! - [`app`]：Tauri 壳层，负责命令注册、托盘、热键、事件与媒体；
//! - [`repo`]：状态落盘，负责 JSON 文件的原子读写。

pub mod app;
pub mod domain;
pub mod repo;

// lib 的单元测试产物要自己挂上 Tauri 的 Windows 资源：
// `cargo:rustc-link-arg-tests` 只覆盖集成测试，单元测试程序没有 comctl32 v6
// 清单，启动时会因找不到 `SetWindowSubclass` 等入口点直接退出（见 `build.rs`）。
#[cfg(all(test, windows))]
#[link(name = "resource", kind = "static")]
unsafe extern "C" {}

use tauri::RunEvent;

/// 构建并启动桌面应用。
///
/// 窗口关闭不退出程序：主窗口只隐藏到托盘，退出由托盘菜单或 `app_quit` 触发。
/// 系统从睡眠恢复时先跑一次心跳再打开今日任务。
///
/// # Panics
///
/// 应用初始化失败时 panic，错误信息为「Tauri 应用启动失败」。
pub fn run() {
    let app = app::build()
        .build(tauri::generate_context!())
        .expect("Tauri 应用启动失败");

    app.run(|handle, event| match event {
        RunEvent::Resumed => app::engine::on_resume(handle),
        RunEvent::ExitRequested {
            api, code: None, ..
        } => api.prevent_exit(),
        _ => {}
    });
}
