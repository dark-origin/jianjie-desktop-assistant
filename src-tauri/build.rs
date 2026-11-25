//! 构建脚本：调用 Tauri 的构建流程，并给集成测试补上 Windows 资源。
//!
//! Windows 上 Tauri 只把清单资源（`libresource.a`）链接进可执行文件本体，
//! 集成测试的测试程序拿不到它，运行时就会因为找不到 comctl32 v6 里的入口点
//! 直接退出。这里把同一份资源也挂到测试目标上，让 `cargo test` 能跑起来。

use std::path::PathBuf;

fn main() {
    tauri_build::build();

    let out_dir = std::env::var("OUT_DIR").expect("构建脚本必须有 OUT_DIR");
    let resource = PathBuf::from(out_dir).join("libresource.a");
    if resource.exists() {
        println!("cargo:rustc-link-arg-tests={}", resource.display());
    }
}
