//! 构建脚本：调用 Tauri 的构建流程，并给测试目标补上 Windows 资源。
//!
//! Windows 上 Tauri 只把清单资源（`libresource.a`）链接进可执行文件本体，
//! 集成测试的测试程序拿不到它，运行时就会因为找不到 comctl32 v6 里的入口点
//! 直接退出。这里把同一份资源也挂到测试目标上，让 `cargo test` 能跑起来。
//!
//! `cargo:rustc-link-arg-tests` 只覆盖集成测试；lib 的单元测试产物（`--test`）
//! 不吃这个参数，由 `src/lib.rs` 里 `#[cfg(test)]` 的 `#[link]` 自己挂同一份资源，
//! 所以这里还要把它的搜索路径放出去（Cargo.toml 的 `[lib] test = false` 已移除，
//! lib 测试目标恢复运行）。

use std::path::PathBuf;

fn main() {
    tauri_build::build();

    let out_dir = std::env::var("OUT_DIR").expect("构建脚本必须有 OUT_DIR");
    // MSVC 工具链下 tauri 生成 `resource.lib`，GNU 工具链生成 `libresource.a`；
    // 找不到时（如尚未编译资源）静默跳过，保持原有行为。
    let resource = ["libresource.a", "resource.lib"]
        .iter()
        .map(|name| PathBuf::from(&out_dir).join(name))
        .find(|path| path.exists());
    if let Some(resource) = resource {
        println!("cargo:rustc-link-arg-tests={}", resource.display());
        println!("cargo:rustc-link-search=native={out_dir}");
    }
}
