//! 六个共享域的仓库与版本号。
//!
//! 多个窗口会同时改同一份数据：设置中心改设置、看板改任务、今日任务改清单。
//! 这里用「读快照 → 本地改 → 带版本号提交」的方式串行化，版本对不上时把最新快照
//! 交回给调用方，由前端重放一次命令。纯结构，不依赖 tauri，可以单独测。

use serde_json::Value;

use crate::domain::error::DomainError;
use crate::domain::model::{CommandError, SharedData, Snapshot};
use crate::repo::{config_repo, db_repo, paths, task_repo};

/// 提交前最多记住多少个域的变化。
pub const DOMAINS: [&str; 6] = ["settings", "reminders", "library", "templates", "board", "today"];

/// 六个域的名称列表，供「全部落盘」「全部联动」使用。
pub fn all_domains() -> Vec<String> {
    DOMAINS.iter().map(|name| (*name).to_string()).collect()
}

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

    /// 把一次已提交但落盘失败的数据退回上一个快照。
    ///
    /// 只在「提交成功、写磁盘失败」时使用：调用方因此可以保证「报错即状态不变」。
    pub fn restore(&mut self, data: Option<SharedData>, revision: u64) {
        self.data = data;
        self.revision = revision;
    }

    /// 从落盘位置加载共享域：设置与提醒在 `<root>/config/settings.yml`，
    /// 模板在 `templates.yml`，看板与今日清单在 `<root>/data/jianjie.db`。
    ///
    /// 内容库不落盘，读回的是空库，随后由内容目录扫描填充。
    /// 任一数据缺失都返回 `Ok(None)`，表示「还没有完整存档」，由启动链路用默认种子播种。
    ///
    /// # Errors
    /// 文件或数据库损坏时返回 [`DomainError`]，调用方保持未初始化。
    pub fn load_from() -> Result<Option<SharedData>, DomainError> {
        let dir = paths::config_dir();
        let Some(config) = config_repo::load(&dir)? else {
            return Ok(None);
        };
        let Some(templates) = task_repo::load_templates(&dir)? else {
            return Ok(None);
        };
        let db = paths::db_path();
        let Some(board) = db_repo::load_board(&db)? else {
            return Ok(None);
        };
        let Some(today) = db_repo::load_today(&db)? else {
            return Ok(None);
        };

        Ok(Some(SharedData {
            config_saved: config.config_saved,
            config_applied: config.config_applied,
            reminders_saved: config.reminders_saved,
            // 内容库不再落盘：启动后由内容目录扫描填充，存档里读回空库即可。
            library: crate::domain::model::Library {
                items: Vec::new(),
                default_video_id: None,
            },
            templates,
            board,
            today,
        }))
    }

    /// 把发生变化的域写回落盘位置；还没初始化时什么也不做。
    ///
    /// 设置与提醒同属 `settings.yml`，任一变化都整体重写；模板写 `templates.yml`，
    /// 看板与今日清单写 `<root>/data/jianjie.db`。内容库是内容目录扫描结果，
    /// 只存在于内存，不会写盘。
    ///
    /// # Errors
    /// 任一文件或数据库写入失败时返回 [`DomainError`]，后续域不再写入。
    pub fn save_domains(&self, domains: &[String]) -> Result<(), DomainError> {
        let Some(data) = self.data.as_ref() else {
            return Ok(());
        };
        let dir = paths::config_dir();
        let changed = |name: &str| domains.iter().any(|domain| domain == name);
        if changed("settings") || changed("reminders") {
            config_repo::save(
                &dir,
                &data.config_saved,
                &data.config_applied,
                &data.reminders_saved,
            )?;
        }

        if changed("templates") {
            task_repo::save_templates(&dir, &data.templates)?;
        }
        if changed("board") {
            db_repo::save_board(&paths::db_path(), &data.board)?;
        }
        if changed("today") {
            db_repo::save_today(&paths::db_path(), &data.today)?;
        }
        Ok(())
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
