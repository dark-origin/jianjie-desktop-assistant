//! 今日任务与模板的 SQLite 仓储。
//!
//! YAML 旧数据按用户决定不导入；首次打开数据库时创建空模板与当天清单。

use std::path::{Path, PathBuf};

use chrono::Local;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::domain::error::DomainError;
use crate::domain::model::{DurationUnit, PopupPosition, Reminder, ReminderKind, ReminderMode};
use crate::domain::{reminder, settings::is_hhmm};

/// SQLite 数据库文件名。
pub const FILE_NAME: &str = "jianjie.db";

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS today_list (
    list_date TEXT PRIMARY KEY,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS today_task (
    id TEXT PRIMARY KEY,
    list_date TEXT NOT NULL,
    parent_id TEXT,
    title TEXT NOT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    completed_at INTEGER,
    extra_json TEXT NOT NULL DEFAULT '{}',
    FOREIGN KEY (list_date) REFERENCES today_list(list_date) ON DELETE CASCADE,
    FOREIGN KEY (parent_id) REFERENCES today_task(id) ON DELETE CASCADE,
    CHECK (is_completed IN (0, 1)),
    CHECK ((is_completed = 0 AND completed_at IS NULL) OR
           (is_completed = 1 AND completed_at IS NOT NULL)),
    CHECK (parent_id IS NULL OR parent_id <> id),
    UNIQUE (list_date, parent_id, sort_order)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_today_task_list_order
    ON today_task(list_date, parent_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_today_task_parent ON today_task(parent_id);
CREATE TABLE IF NOT EXISTS today_template (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS today_template_task (
    id TEXT PRIMARY KEY,
    template_id TEXT NOT NULL,
    parent_id TEXT,
    title TEXT NOT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    completed_at INTEGER,
    extra_json TEXT NOT NULL DEFAULT '{}',
    FOREIGN KEY (template_id) REFERENCES today_template(id) ON DELETE CASCADE,
    FOREIGN KEY (parent_id) REFERENCES today_template_task(id) ON DELETE CASCADE,
    CHECK (is_completed IN (0, 1)),
    CHECK ((is_completed = 0 AND completed_at IS NULL) OR
           (is_completed = 1 AND completed_at IS NOT NULL)),
    CHECK (parent_id IS NULL OR parent_id <> id),
    UNIQUE (template_id, parent_id, sort_order)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_today_template_task_order
    ON today_template_task(template_id, parent_id, sort_order);
CREATE INDEX IF NOT EXISTS idx_today_template_task_parent
    ON today_template_task(parent_id);
CREATE TABLE IF NOT EXISTS reminders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    mode TEXT NOT NULL,
    gap_minutes INTEGER NOT NULL DEFAULT 60,
    gap_unit TEXT,
    active_from TEXT NOT NULL DEFAULT '09:00',
    active_to TEXT NOT NULL DEFAULT '18:00',
    lock_duration INTEGER NOT NULL DEFAULT 0,
    lock_duration_unit TEXT NOT NULL DEFAULT 'min',
    popup_hold INTEGER NOT NULL DEFAULT 30,
    popup_hold_unit TEXT NOT NULL DEFAULT 'sec',
    title TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    content_bg TEXT NOT NULL DEFAULT 'random',
    noise_selection TEXT NOT NULL DEFAULT 'none',
    position TEXT,
    sort_order INTEGER NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (kind IN ('lock', 'popup')),
    CHECK (mode IN ('fixed', 'interval')),
    CHECK (enabled IN (0, 1)),
    CHECK (gap_minutes BETWEEN 5 AND 180),
    CHECK (lock_duration >= 0),
    CHECK (popup_hold >= 0),
    CHECK (lock_duration_unit IN ('sec', 'min', 'hour')),
    CHECK (popup_hold_unit IN ('sec', 'min', 'hour'))
) STRICT;
CREATE TABLE IF NOT EXISTS reminder_time (
    id INTEGER PRIMARY KEY,
    reminder_id TEXT NOT NULL,
    time_of_day TEXT NOT NULL,
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (reminder_id) REFERENCES reminders(id) ON DELETE CASCADE,
    CHECK (length(time_of_day) = 5),
    UNIQUE (reminder_id, sort_order),
    UNIQUE (reminder_id, time_of_day)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_reminders_enabled_order ON reminders(enabled, sort_order);
CREATE INDEX IF NOT EXISTS idx_reminder_time_reminder_order ON reminder_time(reminder_id, sort_order);
CREATE TABLE IF NOT EXISTS storage_migrations (
    migration_key TEXT PRIMARY KEY,
    applied_at INTEGER NOT NULL
) STRICT;
"#;

/// 打开数据库、建立表结构，并为当天建立空清单。
///
/// # Errors
/// 数据库无法打开、初始化或写入当天清单时返回带数据库路径的错误。
pub fn initialize(config_dir: &Path) -> Result<(), DomainError> {
    let mut connection = open(config_dir)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|err| db_error(config_dir, &err))?;
    ensure_reminder_columns(&connection, config_dir)?;
    let date = today_date();
    let now = now_ms();
    let transaction = connection
        .transaction()
        .map_err(|err| db_error(config_dir, &err))?;
    transaction
        .execute(
            "INSERT OR IGNORE INTO today_list(list_date, created_at, updated_at) VALUES (?1, ?2, ?2)",
            params![date, now],
        )
        .map_err(|err| db_error(config_dir, &err))?;
    transaction
        .commit()
        .map_err(|err| db_error(config_dir, &err))
}

/// 为早期建好的数据库补上后加的列。
///
/// `CREATE TABLE IF NOT EXISTS` 对已存在的表不生效，所以新增列必须单步 ALTER；
/// 用 `PRAGMA table_info` 判断列是否已存在，保证幂等。
fn ensure_reminder_columns(connection: &Connection, config_dir: &Path) -> Result<(), DomainError> {
    let mut statement = connection
        .prepare("PRAGMA table_info(reminders)")
        .map_err(|err| db_error(config_dir, &err))?;
    let names: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| db_error(config_dir, &err))?
        .collect::<Result<_, _>>()
        .map_err(|err| db_error(config_dir, &err))?;
    drop(statement);
    if !names.iter().any(|name| name == "position") {
        connection
            .execute_batch("ALTER TABLE reminders ADD COLUMN position TEXT")
            .map_err(|err| db_error(config_dir, &err))?;
        eprintln!("[repo] reminders 表已补充 position 列");
    }
    Ok(())
}

/// 从旧提醒 YAML 导入并读取 SQLite 提醒；导入成功后移除旧 YAML 与备份。
///
/// # Errors
/// YAML 损坏、提醒校验失败或 SQLite 事务失败时保留旧文件并返回错误。
pub fn load_reminders(config_dir: &Path) -> Result<Vec<Reminder>, DomainError> {
    let mut connection = open(config_dir)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|err| db_error(config_dir, &err))?;
    let migrated = migration_applied(&connection, config_dir, "reminders-v1")?;
    if !migrated {
        let legacy = crate::repo::reminder_repo::load(config_dir)?;
        let reminders = legacy.map_or_else(
            || Ok::<Vec<Reminder>, DomainError>(Vec::new()),
            |file| Ok(file.reminders_saved),
        )?;
        for reminder_item in &reminders {
            reminder::validate(reminder_item).map_err(|err| {
                db_error_text(
                    config_dir,
                    &format!("提醒 {} 不合法：{}", reminder_item.id, err.message),
                )
            })?;
        }
        import_reminders(&mut connection, config_dir, &reminders)?;
    }
    let loaded = read_reminders(&connection, config_dir)?;
    cleanup_legacy_reminder_files(config_dir);
    Ok(loaded)
}

/// 保存完整提醒列表并设置 SQLite 导入标记。
///
/// # Errors
/// 校验或数据库事务失败时返回带数据库路径的错误。
pub fn save_reminders(config_dir: &Path, reminders: &[Reminder]) -> Result<(), DomainError> {
    let mut connection = open(config_dir)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|err| db_error(config_dir, &err))?;
    import_reminders(&mut connection, config_dir, reminders)
}

fn migration_applied(
    connection: &Connection,
    config_dir: &Path,
    key: &str,
) -> Result<bool, DomainError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM storage_migrations WHERE migration_key = ?1)",
            [key],
            |row| row.get(0),
        )
        .map_err(|err| db_error(config_dir, &err))
}

fn import_reminders(
    connection: &mut Connection,
    config_dir: &Path,
    reminders: &[Reminder],
) -> Result<(), DomainError> {
    for item in reminders {
        reminder::validate(item).map_err(|err| {
            db_error_text(
                config_dir,
                &format!("提醒 {} 不合法：{}", item.id, err.message),
            )
        })?;
    }
    let transaction = connection
        .transaction()
        .map_err(|err| db_error(config_dir, &err))?;
    transaction
        .execute("DELETE FROM reminders", [])
        .map_err(|err| db_error(config_dir, &err))?;
    let now = now_ms();
    for (index, item) in reminders.iter().enumerate() {
        let mode = reminder_mode_text(item.mode);
        let from = item.from.as_str();
        let to = item.to.as_str();
        let gap_unit = item.gap_unit.map(unit_text);
        let noise_selection = if !item.noise_enabled || item.noise_id == "default" {
            "none".to_string()
        } else if item.noise_id == "random-noise" {
            "random-noise".to_string()
        } else {
            item.noise_id.clone()
        };
        transaction.execute(
            "INSERT INTO reminders(id,name,kind,enabled,mode,gap_minutes,gap_unit,active_from,active_to,lock_duration,lock_duration_unit,popup_hold,popup_hold_unit,title,body,content_bg,noise_selection,position,sort_order,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?20)",
            params![item.id,item.name,kind_text(item.kind),item.enabled,mode,item.gap,gap_unit,from,to,item.lock_duration,unit_text(item.lock_duration_unit),item.popup_hold,unit_text(item.popup_hold_unit),item.title,item.body,item.content_bg,noise_selection,position_text(item.position),index as i64,now],
        ).map_err(|err| db_error(config_dir, &err))?;
        for (time_index, time) in item.times.iter().enumerate() {
            if !is_hhmm(time) {
                return Err(db_error_text(
                    config_dir,
                    &format!("提醒 {} 时间点格式错误：{time}", item.id),
                ));
            }
            transaction.execute("INSERT INTO reminder_time(reminder_id,time_of_day,sort_order,created_at,updated_at) VALUES (?1,?2,?3,?4,?4)",params![item.id,time,time_index as i64,now]).map_err(|err| db_error(config_dir,&err))?;
        }
    }
    transaction.execute("INSERT INTO storage_migrations(migration_key,applied_at) VALUES ('reminders-v1',?1) ON CONFLICT(migration_key) DO UPDATE SET applied_at=excluded.applied_at",[now]).map_err(|err|db_error(config_dir,&err))?;
    transaction
        .commit()
        .map_err(|err| db_error(config_dir, &err))
}

fn read_reminders(
    connection: &Connection,
    config_dir: &Path,
) -> Result<Vec<Reminder>, DomainError> {
    let mut statement=connection.prepare("SELECT id,name,kind,enabled,mode,gap_minutes,gap_unit,active_from,active_to,lock_duration,lock_duration_unit,popup_hold,popup_hold_unit,title,body,content_bg,noise_selection,position FROM reminders ORDER BY sort_order").map_err(|err|db_error(config_dir,&err))?;
    let mut rows = statement
        .query([])
        .map_err(|err| db_error(config_dir, &err))?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().map_err(|err| db_error(config_dir, &err))? {
        let id: String = row.get(0).map_err(|err| db_error(config_dir, &err))?;
        let times = read_reminder_times(connection, config_dir, &id)?;
        let kind: String = row.get(2).map_err(|err| db_error(config_dir, &err))?;
        let mode: String = row.get(4).map_err(|err| db_error(config_dir, &err))?;
        let noise: String = row.get(16).map_err(|err| db_error(config_dir, &err))?;
        result.push(Reminder {
            id: id.clone(),
            name: row.get(1).map_err(|err| db_error(config_dir, &err))?,
            kind: parse_kind(&kind, config_dir)?,
            enabled: row.get(3).map_err(|err| db_error(config_dir, &err))?,
            mode: parse_mode(&mode, config_dir)?,
            gap: row.get(5).map_err(|err| db_error(config_dir, &err))?,
            gap_unit: row
                .get::<_, Option<String>>(6)
                .map_err(|err| db_error(config_dir, &err))?
                .map(|value| parse_unit(&value, config_dir))
                .transpose()?,
            from: row.get(7).map_err(|err| db_error(config_dir, &err))?,
            to: row.get(8).map_err(|err| db_error(config_dir, &err))?,
            times,
            lock_duration: row.get(9).map_err(|err| db_error(config_dir, &err))?,
            lock_duration_unit: parse_unit(
                &row.get::<_, String>(10)
                    .map_err(|err| db_error(config_dir, &err))?,
                config_dir,
            )?,
            title: row.get(13).map_err(|err| db_error(config_dir, &err))?,
            body: row.get(14).map_err(|err| db_error(config_dir, &err))?,
            content_bg: row.get(15).map_err(|err| db_error(config_dir, &err))?,
            popup_hold: row.get(11).map_err(|err| db_error(config_dir, &err))?,
            popup_hold_unit: parse_unit(
                &row.get::<_, String>(12)
                    .map_err(|err| db_error(config_dir, &err))?,
                config_dir,
            )?,
            noise_enabled: noise != "none",
            noise_id: if noise == "none" {
                "default".to_string()
            } else {
                noise
            },
            position: row
                .get::<_, Option<String>>(17)
                .map_err(|err| db_error(config_dir, &err))?
                .map(|value| parse_position(&value, config_dir))
                .transpose()?,
        });
    }
    Ok(result)
}

fn read_reminder_times(
    connection: &Connection,
    config_dir: &Path,
    id: &str,
) -> Result<Vec<String>, DomainError> {
    let mut statement = connection
        .prepare("SELECT time_of_day FROM reminder_time WHERE reminder_id=?1 ORDER BY sort_order")
        .map_err(|err| db_error(config_dir, &err))?;
    let rows = statement
        .query_map([id], |row| row.get(0))
        .map_err(|err| db_error(config_dir, &err))?;
    rows.collect::<Result<Vec<String>, _>>()
        .map_err(|err| db_error(config_dir, &err))
}

fn cleanup_legacy_reminder_files(config_dir: &Path) {
    for name in ["reminders.yml", "reminders.yml.bak"] {
        let path = config_dir.join(name);
        if path.exists()
            && let Err(err) = std::fs::remove_file(&path)
        {
            eprintln!(
                "[sqlite_task_repo] 清理旧提醒文件失败 path={}：{err}",
                path.display()
            );
        }
    }
}

fn reminder_mode_text(mode: ReminderMode) -> &'static str {
    match mode {
        ReminderMode::Fixed => "fixed",
        ReminderMode::Interval => "interval",
    }
}

fn kind_text(kind: ReminderKind) -> &'static str {
    match kind {
        ReminderKind::Lock => "lock",
        ReminderKind::Popup => "popup",
    }
}
fn parse_kind(value: &str, path: &Path) -> Result<ReminderKind, DomainError> {
    match value {
        "lock" => Ok(ReminderKind::Lock),
        "popup" => Ok(ReminderKind::Popup),
        _ => Err(db_error_text(path, &format!("未知提醒类型：{value}"))),
    }
}
fn position_text(position: Option<PopupPosition>) -> Option<&'static str> {
    position.map(|value| match value {
        PopupPosition::BottomRight => "bottomRight",
        PopupPosition::BottomLeft => "bottomLeft",
        PopupPosition::TopRight => "topRight",
        PopupPosition::TopLeft => "topLeft",
        PopupPosition::Center => "center",
    })
}
fn parse_position(value: &str, path: &Path) -> Result<PopupPosition, DomainError> {
    match value {
        "bottomRight" => Ok(PopupPosition::BottomRight),
        "bottomLeft" => Ok(PopupPosition::BottomLeft),
        "topRight" => Ok(PopupPosition::TopRight),
        "topLeft" => Ok(PopupPosition::TopLeft),
        "center" => Ok(PopupPosition::Center),
        _ => Err(db_error_text(path, &format!("未知弹窗位置：{value}"))),
    }
}

fn parse_mode(value: &str, path: &Path) -> Result<ReminderMode, DomainError> {
    match value {
        "fixed" => Ok(ReminderMode::Fixed),
        "interval" => Ok(ReminderMode::Interval),
        _ => Err(db_error_text(path, &format!("未知提醒模式：{value}"))),
    }
}
fn unit_text(unit: DurationUnit) -> &'static str {
    match unit {
        DurationUnit::Sec => "sec",
        DurationUnit::Min => "min",
        DurationUnit::Hour => "hour",
    }
}
fn parse_unit(value: &str, path: &Path) -> Result<DurationUnit, DomainError> {
    match value {
        "sec" => Ok(DurationUnit::Sec),
        "min" => Ok(DurationUnit::Min),
        "hour" => Ok(DurationUnit::Hour),
        _ => Err(db_error_text(path, &format!("未知时间单位：{value}"))),
    }
}

/// 读取当天任务及模板列表。
///
/// # Errors
/// 数据库读取或 JSON 扩展字段解析失败时返回带数据库路径的错误。
pub fn load(config_dir: &Path) -> Result<(Value, Value), DomainError> {
    let connection = open(config_dir)?;
    let date = today_date();
    let today = load_tasks(&connection, config_dir, "today_task", "list_date", &date)?;
    let mut statement = connection
        .prepare("SELECT id, name FROM today_template ORDER BY sort_order")
        .map_err(|err| db_error(config_dir, &err))?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| db_error(config_dir, &err))?;
    let mut templates = Vec::new();
    for row in rows {
        let (id, name) = row.map_err(|err| db_error(config_dir, &err))?;
        let items = load_template_tasks(&connection, config_dir, &id)?;
        templates.push(json!({ "id": id, "name": name, "items": items }));
    }
    Ok((json!({ "items": today }), Value::Array(templates)))
}

/// 在同一事务中保存指定的今日任务和模板数据。
///
/// # Errors
/// 数据校验、SQL 写入或事务提交失败时返回带数据库路径的错误。
pub fn save(
    config_dir: &Path,
    today: Option<&Value>,
    templates: Option<&Value>,
) -> Result<(), DomainError> {
    let mut connection = open(config_dir)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|err| db_error(config_dir, &err))?;
    let transaction = connection
        .transaction()
        .map_err(|err| db_error(config_dir, &err))?;
    let date = today_date();
    let now = now_ms();
    transaction
        .execute(
            "INSERT OR IGNORE INTO today_list(list_date, created_at, updated_at) VALUES (?1, ?2, ?2)",
            params![date, now],
        )
        .map_err(|err| db_error(config_dir, &err))?;
    if let Some(value) = today {
        transaction
            .execute("DELETE FROM today_task WHERE list_date = ?1", [&date])
            .map_err(|err| db_error(config_dir, &err))?;
        let items = value
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| db_error_text(config_dir, "今日清单缺少 items 数组"))?;
        insert_tasks(
            &transaction,
            config_dir,
            "today_task",
            "list_date",
            &date,
            items,
            now,
        )?;
        transaction
            .execute(
                "UPDATE today_list SET updated_at = ?1 WHERE list_date = ?2",
                params![now, date],
            )
            .map_err(|err| db_error(config_dir, &err))?;
    }
    if let Some(value) = templates {
        transaction
            .execute("DELETE FROM today_template", [])
            .map_err(|err| db_error(config_dir, &err))?;
        let list = value
            .as_array()
            .ok_or_else(|| db_error_text(config_dir, "模板数据必须是数组"))?;
        for (index, template) in list.iter().enumerate() {
            let id = string_field(template, "id", config_dir)?;
            let name = string_field(template, "name", config_dir)?;
            transaction
                .execute(
                    "INSERT INTO today_template(id, name, sort_order, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                    params![id, name, index as i64, now],
                )
                .map_err(|err| db_error(config_dir, &err))?;
            let items = template
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| db_error_text(config_dir, "模板缺少 items 数组"))?;
            insert_tasks(
                &transaction,
                config_dir,
                "today_template_task",
                "template_id",
                id,
                items,
                now,
            )?;
        }
    }
    transaction
        .commit()
        .map_err(|err| db_error(config_dir, &err))
}

fn open(config_dir: &Path) -> Result<Connection, DomainError> {
    std::fs::create_dir_all(config_dir).map_err(|err| io_error(config_dir, &err))?;
    let path = database_path(config_dir);
    Connection::open(&path).map_err(|err| db_error(config_dir, &err))
}

/// 返回数据库完整路径，供诊断与测试使用。
pub fn database_path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE_NAME)
}

fn load_tasks(
    connection: &Connection,
    config_dir: &Path,
    table: &str,
    owner_column: &str,
    owner: &str,
) -> Result<Vec<Value>, DomainError> {
    let sql = format!(
        "SELECT id, parent_id, title, is_completed, sort_order, created_at, completed_at, extra_json FROM {table} WHERE {owner_column} = ?1 ORDER BY sort_order"
    );
    let mut statement = connection
        .prepare(&sql)
        .map_err(|err| db_error(config_dir, &err))?;
    let mut rows = statement
        .query([owner])
        .map_err(|err| db_error(config_dir, &err))?;
    let mut records = Vec::new();
    while let Some(row) = rows.next().map_err(|err| db_error(config_dir, &err))? {
        let id: String = row.get(0).map_err(|err| db_error(config_dir, &err))?;
        let parent: Option<String> = row.get(1).map_err(|err| db_error(config_dir, &err))?;
        let title: String = row.get(2).map_err(|err| db_error(config_dir, &err))?;
        let done = row
            .get::<_, i64>(3)
            .map_err(|err| db_error(config_dir, &err))?
            != 0;
        let order: i64 = row.get(4).map_err(|err| db_error(config_dir, &err))?;
        let created: i64 = row.get(5).map_err(|err| db_error(config_dir, &err))?;
        let completed: Option<i64> = row.get(6).map_err(|err| db_error(config_dir, &err))?;
        let extras: String = row.get(7).map_err(|err| db_error(config_dir, &err))?;
        let mut value =
            serde_json::from_str::<Value>(&extras).map_err(|err| db_error(config_dir, &err))?;
        let object = value
            .as_object_mut()
            .ok_or_else(|| db_error_text(config_dir, "extra_json 必须是 JSON 对象"))?;
        object.insert("id".into(), Value::String(id.clone()));
        object.insert("title".into(), Value::String(title));
        object.insert("done".into(), Value::Bool(done));
        object.insert("createdAt".into(), Value::from(created));
        match completed {
            Some(completed_at) => {
                object.insert("completedAt".into(), Value::from(completed_at));
            }
            None => {
                object.remove("completedAt");
            }
        }
        records.push(TaskRecord {
            id,
            parent,
            order,
            value,
        });
    }
    let mut output = Vec::with_capacity(records.len());
    append_children(None, 1, &records, &mut output, config_dir)?;
    Ok(output)
}

struct TaskRecord {
    id: String,
    parent: Option<String>,
    order: i64,
    value: Value,
}

fn append_children(
    parent: Option<&str>,
    level: u64,
    records: &[TaskRecord],
    output: &mut Vec<Value>,
    config_dir: &Path,
) -> Result<(), DomainError> {
    if level > 3 {
        return Err(db_error_text(config_dir, "SQLite任务层级超过三级"));
    }
    let mut children: Vec<&TaskRecord> = records
        .iter()
        .filter(|record| record.parent.as_deref() == parent)
        .collect();
    children.sort_by_key(|record| record.order);
    for record in children {
        let mut value = record.value.clone();
        value
            .as_object_mut()
            .ok_or_else(|| db_error_text(config_dir, "任务记录不是对象"))?
            .insert("level".into(), Value::from(level));
        output.push(value);
        append_children(Some(&record.id), level + 1, records, output, config_dir)?;
    }
    Ok(())
}

fn load_template_tasks(
    connection: &Connection,
    config_dir: &Path,
    template_id: &str,
) -> Result<Vec<Value>, DomainError> {
    load_tasks(
        connection,
        config_dir,
        "today_template_task",
        "template_id",
        template_id,
    )
}

fn insert_tasks(
    transaction: &rusqlite::Transaction<'_>,
    config_dir: &Path,
    table: &str,
    owner_column: &str,
    owner: &str,
    items: &[Value],
    now: i64,
) -> Result<(), DomainError> {
    let mut parent_stack: Vec<Option<String>> = Vec::new();
    let mut sibling_counts: std::collections::HashMap<Option<String>, i64> =
        std::collections::HashMap::new();
    for item in items {
        let id = string_field(item, "id", config_dir)?;
        let title = string_field(item, "title", config_dir)?;
        let level = item
            .get("level")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 3) as usize;
        parent_stack.truncate(level.saturating_sub(1));
        let parent = if level == 1 {
            None
        } else {
            parent_stack.get(level - 2).cloned().flatten()
        };
        if level > 1 && parent.is_none() {
            return Err(db_error_text(config_dir, "任务层级缺少有效父任务"));
        }
        let order = sibling_counts.entry(parent.clone()).or_default();
        let done = item.get("done").and_then(Value::as_bool).unwrap_or(false);
        let created = item.get("createdAt").and_then(Value::as_i64).unwrap_or(now);
        let completed = done.then(|| {
            item.get("completedAt")
                .and_then(Value::as_i64)
                .unwrap_or(now)
        });
        let mut extras = item.as_object().cloned().unwrap_or_default();
        for key in ["id", "title", "level", "done", "createdAt", "completedAt"] {
            extras.remove(key);
        }
        let extras = serde_json::to_string(&Value::Object(extras))
            .map_err(|err| db_error(config_dir, &err))?;
        let sql = format!(
            "INSERT INTO {table}(id, {owner_column}, parent_id, title, is_completed, sort_order, created_at, updated_at, completed_at, extra_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
        );
        transaction
            .execute(
                &sql,
                params![
                    id, owner, parent, title, done, *order, created, now, completed, extras
                ],
            )
            .map_err(|err| db_error(config_dir, &err))?;
        *order += 1;
        if parent_stack.len() < level {
            parent_stack.resize(level, None);
        }
        parent_stack[level - 1] = Some(id.to_string());
    }
    Ok(())
}

fn string_field<'a>(value: &'a Value, key: &str, path: &Path) -> Result<&'a str, DomainError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| db_error_text(path, &format!("任务/模板缺少字符串字段 {key}")))
}

fn today_date() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn db_error(path: &Path, err: &impl std::fmt::Display) -> DomainError {
    let path = database_path(path);
    DomainError::storage(format!("SQLite 操作失败：{err}"), &path)
}

fn db_error_text(path: &Path, message: &str) -> DomainError {
    let path = database_path(path);
    DomainError::storage(message.to_string(), &path)
}

fn io_error(path: &Path, err: &std::io::Error) -> DomainError {
    DomainError::storage(format!("创建数据库目录失败：{err}"), &path.join(FILE_NAME))
}
