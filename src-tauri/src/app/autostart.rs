//! 开机自启：把「开机自启」开关真正落到系统层（需求 R02-07）。
//!
//! Windows 上是 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的一个
//! 字符串值，内容为「当前 exe 的绝对路径 + `--minimized`」。`--minimized` 的语义
//! 由壳层约定：进程被开机自启拉起时只留在托盘，不自动弹出主窗口（见
//! [`launch_minimized`] 与 `app::build` 的启动分支）。
//!
//! 规则与系统调用分家：本模块只做「开关 → 注册表值」的映射与读写，开关本身的
//! 联动校验留在 [`crate::domain::settings`]。注册表读写抽成 [`RunKeyStore`]，
//! 单测用内存替身，不会碰用户真实注册表。

use std::io;
use std::path::Path;

/// 开机自启所在的注册表子键（相对 `HKEY_CURRENT_USER`）。
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// 本程序在 `Run` 键里的值名。用 ASCII，避免不同区域设置的编码差异。
pub const VALUE_NAME: &str = "JianjieDesktopAssistant";

/// 开机自启时附带的命令行参数：启动后只留在托盘。
pub const MINIMIZED_ARG: &str = "--minimized";

/// 注册表读写的最小接口。
///
/// 真实实现是 [`WindowsRunKey`]；单测注入内存替身，读写不触碰用户注册表。
pub trait RunKeyStore {
    /// 读当前登记的命令行；没有登记时返回 `None`。
    ///
    /// # Errors
    /// 注册表打不开或值类型不是字符串时返回系统错误。
    fn read(&self) -> io::Result<Option<String>>;

    /// 写入登记的命令行，覆盖同名的旧值。
    ///
    /// # Errors
    /// 没有写权限或子键不可创建时返回系统错误。
    fn write(&self, value: &str) -> io::Result<()>;

    /// 删除登记；本来就没有登记时视为成功。
    ///
    /// # Errors
    /// 没有写权限时返回系统错误。
    fn remove(&self) -> io::Result<()>;
}

/// 注册表里应该登记的命令行：exe 路径加双引号（路径可能含空格），再带 `--minimized`。
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\" {MINIMIZED_ARG}", exe.display())
}

/// 让注册表状态与开关一致：开启写命令行，关闭删除登记。
///
/// 幂等：重复同步同一状态不会报错，也不会留下重复项。
///
/// # Errors
/// 注册表读写失败时原样返回系统错误。
pub fn apply(store: &dyn RunKeyStore, enabled: bool, exe: &Path) -> io::Result<()> {
    if enabled {
        store.write(&command_line(exe))
    } else {
        store.remove()
    }
}

/// 按设置里的 `auto_start` 同步一次注册表。
///
/// 拿不到当前 exe 路径或写注册表失败时只记一条错误日志，不打断启动流程：
/// 自启登记失败不应该让程序起不来。
pub fn sync_from_config(auto_start: bool) {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => {
            eprintln!("[autostart] 取当前 exe 路径失败，跳过开机自启同步：{err}");
            return;
        }
    };
    if let Err(err) = sync_platform(auto_start, &exe) {
        eprintln!("[autostart] 同步开机自启失败：{err}");
    }
}

/// 平台相关的同步入口：只有 Windows 有注册表。
#[cfg(windows)]
fn sync_platform(auto_start: bool, exe: &Path) -> io::Result<()> {
    apply(&WindowsRunKey, auto_start, exe)
}

/// 非 Windows 平台没有这份注册表，开关只在设置里保留取值。
#[cfg(not(windows))]
fn sync_platform(_auto_start: bool, _exe: &Path) -> io::Result<()> {
    Ok(())
}

/// 本次进程是否由开机自启拉起（命令行带 `--minimized`）。
///
/// 届时壳层跳过 `windows::show_main`，窗口只在托盘图标与热键里打开。
pub fn launch_minimized() -> bool {
    std::env::args().any(|arg| arg == MINIMIZED_ARG)
}

/// `HKEY_CURRENT_USER\...\Run` 的真实实现。
#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsRunKey;

#[cfg(windows)]
impl RunKeyStore for WindowsRunKey {
    fn read(&self) -> io::Result<Option<String>> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE};

        let key = match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_QUERY_VALUE)
        {
            Ok(key) => key,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };
        match key.get_value::<String, _>(VALUE_NAME) {
            Ok(value) => Ok(Some(value)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    fn write(&self, value: &str) -> io::Result<()> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

        let key = match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
        {
            // `Run` 键由系统创建，正常都在；缺失时自行建出来。
            Ok(key) => key,
            Err(err) if err.kind() == io::ErrorKind::NotFound => RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(RUN_KEY)
                .map(|(key, _)| key)?,
            Err(err) => return Err(err),
        };
        key.set_value(VALUE_NAME, &value)
    }

    fn remove(&self) -> io::Result<()> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

        let key = match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
        {
            Ok(key) => key,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        match key.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io;
    use std::path::Path;

    use super::{apply, command_line, RunKeyStore, MINIMIZED_ARG, VALUE_NAME};

    /// 内存替身：只记一个值，验证映射与幂等性，不碰真实注册表。
    #[derive(Debug, Default)]
    struct MemoryStore {
        value: RefCell<Option<String>>,
        /// 记录每次写入，用来核对「重复同步只写一次」。
        writes: RefCell<Vec<String>>,
    }

    impl RunKeyStore for MemoryStore {
        fn read(&self) -> io::Result<Option<String>> {
            Ok(self.value.borrow().clone())
        }

        fn write(&self, value: &str) -> io::Result<()> {
            *self.value.borrow_mut() = Some(value.to_string());
            self.writes.borrow_mut().push(value.to_string());
            Ok(())
        }

        fn remove(&self) -> io::Result<()> {
            *self.value.borrow_mut() = None;
            Ok(())
        }
    }

    /// 子键路径与值名不能带引号或空格，否则写错位置。
    #[test]
    fn value_name_is_plain_ascii() {
        assert!(VALUE_NAME.is_ascii());
        assert!(!VALUE_NAME.contains('"'));
        assert!(!VALUE_NAME.contains(' '));
    }

    /// 命令行是「带双引号的 exe 路径 + 空格 + --minimized」。
    #[test]
    fn command_line_quotes_exe_and_appends_minimized() {
        let exe = Path::new(r"C:\Program Files\简颉\jianjie.exe");
        let line = command_line(exe);
        assert_eq!(line, format!("\"{}\" {MINIMIZED_ARG}", exe.display()));
        assert!(line.ends_with(" --minimized"));
        assert!(line.starts_with('"') && line.contains("\" --"));
    }

    /// 开启开关时写入命令行。
    #[test]
    fn enable_writes_command_line() {
        let store = MemoryStore::default();
        let exe = Path::new(r"D:\apps\jianjie.exe");
        apply(&store, true, exe).expect("写入内存替身不应失败");
        assert_eq!(store.read().unwrap(), Some(command_line(exe)));
        assert_eq!(store.writes.borrow().len(), 1);
    }

    /// 关闭开关时删除登记；重复关闭不报错。
    #[test]
    fn disable_removes_registration_idempotently() {
        let store = MemoryStore::default();
        let exe = Path::new(r"D:\apps\jianjie.exe");
        apply(&store, true, exe).expect("写入不应失败");
        apply(&store, false, exe).expect("删除不应失败");
        assert_eq!(store.read().unwrap(), None);
        apply(&store, false, exe).expect("重复删除不应失败");
        assert_eq!(store.read().unwrap(), None);
    }

    /// 重复开启只保留一条最新值，不会累积。
    #[test]
    fn repeated_enable_keeps_single_value() {
        let store = MemoryStore::default();
        let exe = Path::new(r"D:\apps\jianjie.exe");
        apply(&store, true, exe).expect("首次写入不应失败");
        apply(&store, true, exe).expect("再次写入不应失败");
        assert_eq!(store.read().unwrap(), Some(command_line(exe)));
        assert_eq!(store.writes.borrow().len(), 2);
    }
}
