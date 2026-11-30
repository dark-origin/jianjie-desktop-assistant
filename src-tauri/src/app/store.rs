//! 六个共享域的仓库与版本号。
//!
//! 多个窗口会同时改同一份数据：设置中心改设置、看板改任务、今日任务改清单。
//! 这里用「读快照 → 本地改 → 带版本号提交」的方式串行化，版本对不上时把最新快照
//! 交回给调用方，由前端重放一次命令。纯结构，不依赖 tauri，可以单独测。

use serde_json::Value;

use crate::domain::error::DomainError;
use crate::domain::model::{CommandError, SharedData, Snapshot};
use crate::repo::{board_repo, config_repo, paths, reminder_repo, task_repo, today_repo};

/// 提交前最多记住多少个域的变化。
pub const DOMAINS: [&str; 6] = [
    "settings",
    "reminders",
    "library",
    "templates",
    "board",
    "today",
];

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

    /// 从落盘位置加载共享域：设置与提醒分别在 `<root>/config/settings.yml`、
    /// `reminders.yml`，模板在 `templates.yml`，看板与今日清单分别在
    /// `board.yml`、`today.yml`。
    ///
    /// 内容库不落盘，读回的是空库，随后由内容目录扫描填充。
    /// 任一数据缺失都返回 `Ok(None)`，表示「还没有完整存档」，由启动链路用默认种子播种。
    ///
    /// # Errors
    /// 任一文件损坏时返回 [`DomainError`]，调用方保持未初始化。
    pub fn load_from() -> Result<Option<SharedData>, DomainError> {
        let dir = paths::config_dir();
        let Some(config) = config_repo::load(&dir)? else {
            warn_missing(config_repo::FILE_NAME);
            return Ok(None);
        };
        let Some(reminders) = reminder_repo::load(&dir)? else {
            warn_missing(reminder_repo::FILE_NAME);
            return Ok(None);
        };
        let Some(templates) = task_repo::load_templates(&dir)? else {
            warn_missing(task_repo::TEMPLATES_FILE);
            return Ok(None);
        };
        // 缺失的一侧用空结构补齐并立即落盘：有任一侧旧数据说明用户用过应用，
        // 整体重播种会丢掉它；空缺一侧补空，保证读写两边都可用。
        let (board, today) = match load_todo(&dir)? {
            (Some(board), Some(today)) => (board, today),
            (Some(board), None) => (board, seed_empty_today(&dir)?),
            (None, Some(today)) => (seed_empty_board(&dir)?, today),
            (None, None) => (seed_empty_board(&dir)?, seed_empty_today(&dir)?),
        };

        Ok(Some(SharedData {
            config_saved: config.config_saved,
            config_applied: config.config_applied,
            reminders_saved: reminders.reminders_saved,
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
    /// 设置写 `settings.yml`、提醒写 `reminders.yml`、模板写 `templates.yml`；
    /// 看板写 `board.yml`、今日清单写 `today.yml`，各自变化只重写各自的文件。
    /// 内容库是内容目录扫描结果，
    /// 只存在于内存，不会写盘。
    ///
    /// 四个文件依次写入，不具跨文件原子性；中途失败时先写成功的文件已落盘，
    /// 内存会回滚到提交前，因此磁盘可能比内存新。
    ///
    /// # Errors
    /// 任一文件写入失败时返回 [`DomainError`]，后续域不再写入。
    pub fn save_domains(&self, domains: &[String]) -> Result<(), DomainError> {
        let Some(data) = self.data.as_ref() else {
            return Ok(());
        };
        let dir = paths::config_dir();
        let changed = |name: &str| domains.iter().any(|domain| domain == name);
        if changed("settings") {
            config_repo::save(&dir, &data.config_saved, &data.config_applied)?;
        }

        if changed("reminders") {
            reminder_repo::save(&dir, &data.reminders_saved)?;
        }
        if changed("templates") {
            task_repo::save_templates(&dir, &data.templates)?;
        }
        if changed("board") {
            board_repo::save(&dir, &data.board)?;
        }
        if changed("today") {
            today_repo::save(&dir, &data.today)?;
        }
        Ok(())
    }
}

/// 看板空结构：没有分组，`laneWidth` 取种子默认宽度。
fn empty_board() -> Value {
    serde_json::json!({ "lanes": [], "laneWidth": 360, "hideDone": false })
}

/// 今日清单空结构：只有空清单。
fn empty_today() -> Value {
    serde_json::json!({ "items": [] })
}

/// 立即落盘一份空看板；失败只告警，内存里仍有数据，界面不致不可用。
fn seed_empty_board(dir: &std::path::Path) -> Result<Value, DomainError> {
    let value = empty_board();
    board_repo::save(dir, &value)?;
    Ok(value)
}

/// 立即落盘一份空今日清单；失败只告警。
fn seed_empty_today(dir: &std::path::Path) -> Result<Value, DomainError> {
    let value = empty_today();
    today_repo::save(dir, &value)?;
    Ok(value)
}

/// 读取看板与今日清单：优先各自的 `board.yml`、`today.yml`。
///
/// 两份新文件都不在时回退读旧版 `todo.yml`（看板与今日清单曾合存一份）；
/// 落盘后新文件即成为唯一事实源，旧文件不再读。
///
/// # Errors
/// 任一文件损坏时返回 [`DomainError`]。
fn load_todo(dir: &std::path::Path) -> Result<(Option<Value>, Option<Value>), DomainError> {
    let board = board_repo::load(dir)?;
    let today = today_repo::load(dir)?;
    if board.is_none() && today.is_none() {
        // 两个新文件都不在：尝试旧版合并存档。
        if let Some(todo) = legacy_todo::load(dir)? {
            return Ok((Some(todo.board), Some(todo.today)));
        }
    }
    Ok((board, today))
}

/// 旧版合并存档 `todo.yml` 的结构，仅供从分文件方案之前的数据迁移。
mod legacy_todo {
    use serde::Deserialize;
    use serde_json::Value;

    use crate::domain::error::DomainError;
    use crate::repo::read_yaml_with_recovery;

    /// 文件名。
    pub const FILE_NAME: &str = "todo.yml";

    /// `todo.yml` 的内容。
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TodoFile {
        /// 计划看板。
        pub board: Value,
        /// 今日清单。
        pub today: Value,
    }

    /// 读取旧版合并存档；文件不存在时返回 `Ok(None)`。
    ///
    /// # Errors
    /// 文件损坏且备份也不可用时返回 [`DomainError`]。
    pub fn load(dir: &std::path::Path) -> Result<Option<TodoFile>, DomainError> {
        read_yaml_with_recovery(&dir.join(FILE_NAME))
    }
}

/// 存档缺文件时打出告警：启动链路拿不到完整存档，会用默认种子重新播种。
///
/// 缺文件不是错误（首次启动就是这种状态），但「曾经有存档、后来少了一份」
/// 会让用户数据看起来凭空消失，所以用 stderr 留一行可检索的痕迹。
fn warn_missing(file_name: &str) {
    eprintln!("配置存档缺失：{file_name}；将用默认种子重新播种");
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
