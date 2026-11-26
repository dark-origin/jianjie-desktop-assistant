//! repo::paths 的行为：`JIANJIE_HOME` 重定向根目录，并按约定建好子目录。
//!
//! 环境变量是进程级共享状态，用例用一把锁串行执行；临时目录取自
//! `CARGO_TARGET_TMPDIR`，每次运行先清空，跑完不残留。

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use jianjie_desktop_assistant_lib::repo::paths;

/// 串行访问 `JIANJIE_HOME` 的锁；环境变量进程级共享，并行会互相覆盖。
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// 为单个用例准备独立目录：同一用例重复运行时先清空旧内容。
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("paths-test")
        .join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("清理旧测试目录");
    }
    fs::create_dir_all(&dir).expect("建立测试目录");
    dir
}

/// 用例结束时清掉 `JIANJIE_HOME`，避免断言失败后污染后续用例。
struct HomeEnvGuard;

impl Drop for HomeEnvGuard {
    fn drop(&mut self) {
        // SAFETY: edition 2024 的 `remove_var` 是 unsafe；调用方持有 `ENV_LOCK`，
        // 用例进程里没有其他线程并发读写环境变量。
        unsafe { std::env::remove_var(paths::ROOT_ENV) };
    }
}

/// 把 `JIANJIE_HOME` 指到新的临时目录后执行用例，返回用例结果。
fn with_home<T>(name: &str, run: impl FnOnce(PathBuf) -> T) -> T {
    let _lock = ENV_LOCK.lock().expect("环境变量锁被污染");
    let home = temp_dir(name).join("nested/home");
    // SAFETY: 同上，已在 `ENV_LOCK` 内串行设置，且没有其他线程读取该变量。
    unsafe { std::env::set_var(paths::ROOT_ENV, &home) };
    let _guard = HomeEnvGuard;
    run(home)
}

#[test]
fn init_dirs_creates_base_dirs_under_home_override() {
    with_home("init", |home| {
        paths::init_dirs();

        assert_eq!(paths::root_dir(), home, "根目录应取自 JIANJIE_HOME");
        for name in ["config", "data", "cache"] {
            assert!(
                home.join(name).is_dir(),
                "{name} 目录应存在：{}",
                home.join(name).display()
            );
        }
        // cache 本次只建目录，不放内容。
        let entries = fs::read_dir(home.join("cache"))
            .expect("读取 cache")
            .count();
        assert_eq!(entries, 0, "cache 目录应为空");
    });
}

#[test]
fn child_dirs_are_created_and_nested_under_data() {
    with_home("children", |home| {
        let noise = paths::noise_audio_dir();
        let library = paths::library_media_dir();
        let db = paths::db_path();
        let data = home.join("data");

        assert_eq!(noise, data.join("noise"));
        assert_eq!(library, data.join("library"));
        assert_eq!(db, data.join("jianjie.db"));
        assert!(noise.is_dir(), "音频目录应由调用创建");
        assert!(library.is_dir(), "媒体目录应由调用创建");
        assert!(paths::config_dir().is_dir(), "配置目录应由调用创建");
        assert!(!db.exists(), "db_path 只给路径，不创建数据库文件");
    });
}

#[test]
fn root_dir_without_override_is_an_existing_directory() {
    let _lock = ENV_LOCK.lock().expect("环境变量锁被污染");
    // SAFETY: 已持有 `ENV_LOCK`，用例进程里没有其他线程并发读写环境变量。
    unsafe { std::env::remove_var(paths::ROOT_ENV) };
    let _guard = HomeEnvGuard;

    let root = paths::root_dir();
    assert!(root.is_dir(), "没有覆盖时根目录应存在：{}", root.display());
}
