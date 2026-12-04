//! 单实例守卫：同一时刻只允许运行一个简颉桌面助手进程。
//!
//! Windows 实现用命名互斥量：第一个进程创建并持有 `Global\...` 互斥量，第二个
//! 进程调用 `CreateMutexW` 会拿到同一个内核对象并读到 `ERROR_ALREADY_EXISTS`，
//! 据此判定「已有实例在运行」。互斥量靠「创建它的进程还活着」占位，因此句柄
//! 保留到进程退出，不调用 `CloseHandle`。
//!
//! 判定失败（例如没有创建内核对象的权限）时按「放行」处理：宁可多开一次，
//! 也不应该让用户完全打不开程序。
//!
//! 已知取舍：不向已有实例发送「把主窗口提到前台」的请求。可靠的窗口唤起需要
//! 自己的 IPC 通道（tauri 官方 single-instance 插件正是为此存在），本模块刻意
//! 不引入；冲突时只提示「已在运行」并让启动失败退出。

use std::io;

/// 互斥量名。`Global\` 前缀让不同登录会话共享同一份判定，ASCII 避免区域设置
/// 带来的编码差异。
pub const MUTEX_NAME: &str = r"Global\com.jianjie.desktop-singleton";

/// 判定「本进程能否占位」的后端；生产实现是 Windows 命名互斥量，单测注入替身。
pub trait SingletonBackend {
    /// 尝试占位。
    ///
    /// 返回 `Ok(true)` 表示已有实例持有同名互斥量，`Ok(false)` 表示本次占位成功。
    ///
    /// # Errors
    /// 无法创建或打开内核对象时返回系统错误。
    fn acquire(&self, name: &str) -> io::Result<bool>;
}

/// 占位成功的凭证；进程存活期间一直有效，说明本进程是唯一实例。
///
/// 目前没有需要释放的东西：互斥量句柄由后端保留到进程退出。
#[derive(Debug)]
pub struct Guard {
    /// 私有字段，禁止外部构造。
    _private: (),
}

/// 用系统命名互斥量占位。应在创建任何窗口之前调用。
///
/// 互斥量句柄由后端存进模块静态，进程退出时才被系统回收；这里不需要额外保管
/// 返回值。
///
/// # Errors
/// 已有实例在运行时返回提示文案，调用方应让启动失败（退出码非零）。
pub fn claim_system() -> Result<(), String> {
    claim(&SystemBackend).map(|_guard| ())
}

/// 检查并占位：已有实例在运行时返回错误。
///
/// # Errors
/// 已有实例在运行时返回提示文案；内核对象创建失败只记日志并放行。
pub fn claim(backend: &dyn SingletonBackend) -> Result<Guard, String> {
    match backend.acquire(MUTEX_NAME) {
        Ok(false) => Ok(Guard { _private: () }),
        Ok(true) => Err("简颉桌面助手已在运行，本次启动取消。".to_string()),
        Err(err) => {
            eprintln!("[single-instance] 创建单实例互斥量失败，跳过双开检查：{err}");
            Ok(Guard { _private: () })
        }
    }
}

/// 系统互斥量句柄。故意保留到进程退出，不调用 `CloseHandle`。
#[cfg(windows)]
static MUTEX_HANDLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Windows 命名互斥量后端。
#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
struct SystemBackend;

#[cfg(windows)]
impl SingletonBackend for SystemBackend {
    fn acquire(&self, name: &str) -> io::Result<bool> {
        use std::sync::atomic::Ordering;

        use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: 名字是以 0 结尾的 UTF-16 缓冲区，生命周期覆盖本调用；不要求初始
        // 所有权、不指定安全属性，因此第一个参数传空指针是允许的。
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
        // SAFETY: `GetLastError` 只读当前线程的错误码，没有前置条件；必须在
        // `CreateMutexW` 之后立刻读取，中间不能插入别的系统调用。
        let last = unsafe { GetLastError() };
        if handle.is_null() {
            return Err(io::Error::from_raw_os_error(last as i32));
        }
        MUTEX_HANDLE.store(handle as usize, Ordering::SeqCst);
        Ok(last == ERROR_ALREADY_EXISTS)
    }
}

/// 非 Windows 平台没有命名互斥量：既不拦启动，也不新增依赖。
#[cfg(not(windows))]
#[derive(Debug, Default, Clone, Copy)]
struct SystemBackend;

#[cfg(not(windows))]
impl SingletonBackend for SystemBackend {
    fn acquire(&self, _name: &str) -> io::Result<bool> {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io;

    use super::{MUTEX_NAME, SingletonBackend, claim};

    /// 返回预设结果的内存替身，记录被调用的次数与名字。
    #[derive(Default)]
    struct FakeBackend {
        /// `acquire` 要返回的结果；`true` 表示「已有实例」。
        already: bool,
        /// 是否模拟系统调用失败。
        fail: bool,
        /// 被调用次数。
        calls: Cell<usize>,
        /// 最近一次传入的互斥量名。
        last_name: Cell<Option<String>>,
    }

    impl SingletonBackend for FakeBackend {
        fn acquire(&self, name: &str) -> io::Result<bool> {
            self.calls.set(self.calls.get() + 1);
            self.last_name.set(Some(name.to_string()));
            if self.fail {
                return Err(io::Error::other("模拟失败"));
            }
            Ok(self.already)
        }
    }

    /// 互斥量名必须带 `Global\` 前缀且全是 ASCII。
    #[test]
    fn mutex_name_is_global_and_ascii() {
        assert!(MUTEX_NAME.is_ascii(), "互斥量名必须是 ASCII：{MUTEX_NAME}");
        assert!(
            MUTEX_NAME.starts_with(r"Global\"),
            "需要 Global\\ 前缀以覆盖所有会话"
        );
        assert!(!MUTEX_NAME.contains(' '), "互斥量名不能含空格");
    }

    /// 第一个实例占位成功。
    #[test]
    fn first_instance_claims_slot() {
        let backend = FakeBackend::default();
        let _guard = claim(&backend).expect("首个实例不应被拦");
        assert_eq!(backend.calls.get(), 1);
        assert_eq!(backend.last_name.take().as_deref(), Some(MUTEX_NAME));
    }

    /// 第二个实例被拦，且错误文案说明「已在运行」。
    #[test]
    fn duplicate_instance_is_rejected() {
        let backend = FakeBackend {
            already: true,
            ..FakeBackend::default()
        };
        let err = claim(&backend).expect_err("重复实例必须被拒绝");
        assert!(err.contains("已在运行"), "错误文案应说明原因：{err}");
    }

    /// 系统调用失败时放行：不能让双开检查变成「打不开程序」。
    #[test]
    fn backend_error_does_not_block_startup() {
        let backend = FakeBackend {
            fail: true,
            ..FakeBackend::default()
        };
        claim(&backend).expect("后端失败时应放行");
        assert_eq!(backend.calls.get(), 1);
    }

    /// 真实互斥量：同一名字第二次创建会被系统报告为「已存在」。
    #[cfg(windows)]
    #[test]
    fn real_mutex_reports_second_acquire() {
        let name = format!(
            "Global\\com.jianjie.desktop-singleton-test-{}",
            std::process::id()
        );
        let backend = super::SystemBackend;
        assert!(!backend.acquire(&name).expect("首次创建应成功"));
        assert!(
            backend
                .acquire(&name)
                .expect("第二次创建应成功但报告已存在")
        );
    }
}
