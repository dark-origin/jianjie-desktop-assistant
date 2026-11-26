//! 六个共享域的仓库与版本号。
//!
//! 多个窗口会同时改同一份数据：设置中心改设置、看板改任务、今日任务改清单。
//! 这里用「读快照 → 本地改 → 带版本号提交」的方式串行化，版本对不上时把最新快照
//! 交回给调用方，由前端重放一次命令。纯结构，不依赖 tauri，可以单独测。

use serde_json::Value;

use crate::domain::model::{CommandError, SharedData, Snapshot};

/// 提交前最多记住多少个域的变化。
pub const DOMAINS: [&str; 6] = ["settings", "reminders", "library", "templates", "board", "today"];

/// 共享数据仓库。
#[derive(Debug, Default)]
pub struct SharedStore {
    /// 版本号：每次提交加一。
    revision: u64,
    /// 数据本体；`None` 表示还没有初始化。
    data: Option<SharedData>,
}

impl SharedStore {
    /// 当前快照。
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            revision: self.revision,
            initialized: self.data.is_some(),
            data: self.data.clone(),
        }
    }

    /// 已初始化的数据。
    pub fn data(&self) -> Option<&SharedData> {
        self.data.as_ref()
    }

    /// 写入基准数据；已经初始化过时忽略并返回现状。
    ///
    /// # Returns
    /// 写入后的快照，以及本次是否真的写入了。
    pub fn init(&mut self, data: SharedData) -> (Snapshot, bool) {
        if self.data.is_some() {
            return (self.snapshot(), false);
        }
        self.revision = 1;
        self.data = Some(data);
        (self.snapshot(), true)
    }

    /// 带版本号提交。
    ///
    /// # Errors
    /// `base_revision` 与当前版本不一致时返回 `stale`，并带上最新快照。
    pub fn commit(
        &mut self,
        base_revision: u64,
        data: SharedData,
    ) -> Result<(Snapshot, Vec<String>), CommandError> {
        if base_revision != self.revision {
            return Err(CommandError {
                ok: false,
                code: "stale".into(),
                message: "数据已被其它窗口修改，请重试".into(),
                stale: Some(Box::new(self.snapshot())),
            });
        }
        let changed = match &self.data {
            Some(previous) => diff_domains(previous, &data),
            None => DOMAINS.iter().map(|name| (*name).to_string()).collect(),
        };
        self.revision += 1;
        self.data = Some(data);
        Ok((self.snapshot(), changed))
    }
}

/// 比较两个快照里哪些域发生了变化。
fn diff_domains(previous: &SharedData, next: &SharedData) -> Vec<String> {
    let mut changed = Vec::new();
    let pairs: [(&str, Value, Value); 6] = [
        (
            "settings",
            serde_json::json!([previous.config_saved, previous.config_applied]),
            serde_json::json!([next.config_saved, next.config_applied]),
        ),
        (
            "reminders",
            serde_json::to_value(&previous.reminders_saved).unwrap_or(Value::Null),
            serde_json::to_value(&next.reminders_saved).unwrap_or(Value::Null),
        ),
        (
            "library",
            serde_json::to_value(&previous.library).unwrap_or(Value::Null),
            serde_json::to_value(&next.library).unwrap_or(Value::Null),
        ),
        (
            "templates",
            previous.templates.clone(),
            next.templates.clone(),
        ),
        ("board", previous.board.clone(), next.board.clone()),
        ("today", previous.today.clone(), next.today.clone()),
    ];
    for (name, before, after) in pairs {
        if before != after {
            changed.push(name.to_string());
        }
    }
    changed
}
