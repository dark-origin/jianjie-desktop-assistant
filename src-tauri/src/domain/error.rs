//! 领域错误：带机器可读的业务码与可直接展示的中文消息。
//!
//! 落盘层与规则层共用这一个错误类型，避免到处定义零散的 `io::Error`。
//! 涉及文件时把路径一并带上，便于日志与提示条直接展示。

use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::model::CommandError;

/// 落盘相关错误的业务码。
pub const CODE_STORAGE: &str = "storage";

/// 领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainError {
    /// 机器可读的业务码，例如 `storage`。
    pub code: String,
    /// 可直接展示的中文消息。
    pub message: String,
    /// 出错时涉及的文件路径。
    pub path: Option<PathBuf>,
}

impl DomainError {
    /// 新建一条错误。
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            path: None,
        }
    }

    /// 附加文件路径。
    #[must_use]
    pub fn with_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// 落盘错误：统一业务码为 [`CODE_STORAGE`]，并带上文件路径。
    pub fn storage(message: impl Into<String>, path: &Path) -> Self {
        Self::new(CODE_STORAGE, message).with_path(path)
    }

    /// 出错文件路径。
    pub fn file_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

impl fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(path) => write!(
                formatter,
                "{}（{}，路径：{}）",
                self.message,
                self.code,
                path.display()
            ),
            None => write!(formatter, "{}（{}）", self.message, self.code),
        }
    }
}

impl std::error::Error for DomainError {}

impl From<DomainError> for CommandError {
    fn from(err: DomainError) -> Self {
        let message = err.to_string();
        Self {
            ok: false,
            code: err.code,
            message,
            stale: None,
        }
    }
}
