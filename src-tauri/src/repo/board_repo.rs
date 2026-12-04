//! `board.json`：计划看板。
//!
//! 落盘结构是「一级分类 → 二级分组 → 任务」的嵌套形式（用户要求的两级分类模型）：
//!
//! ```json
//! {
//!   "version": 2,
//!   "laneWidth": 462,
//!   "categories": [
//!     { "id": "c1", "name": "项目研发", "color": "#07C160", "folded": false,
//!       "groups": [ { "id": "l1", "name": "...", "tasks": [ ... ] } ] }
//!   ]
//! }
//! ```
//!
//! 命令层使用的仍是「扁平分组 + 归属表」的内存结构，本模块负责双向转换，
//! 因此上层调用点不变。旧版 `board.yml`（扁平结构）在首次读取时迁移成新文件。

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::{read_json_with_recovery, read_yaml, write_json_with_backup};
use crate::domain::error::DomainError;

/// 文件名（新版 JSON）。
pub const FILE_NAME: &str = "board.json";

/// 旧版 YAML 文件名，仅用于一次性迁移。
pub const LEGACY_FILE_NAME: &str = "board.yml";

/// 未分类在落盘文件里的固定 id 与名称。
const UNCATEGORIZED_ID: &str = "uncategorized";
/// 未分类的固定配色。
const UNCATEGORIZED_COLOR: &str = "#6B6B6B";

/// 读取看板并转换成命令层使用的扁平结构。
///
/// 读取顺序：`board.json` → 旧版 `board.yml`。
/// 命中旧文件时先转成新结构并立即写回，之后只读 `board.json`。
///
/// 更早的 `todo.yml`（看板与今日清单合存）由 `app::store` 统一迁移，
/// 不在这里读取——否则会只取走看板、丢掉同一文件里的今日清单。
///
/// # Errors
/// 文件损坏且备份也不可用时返回 [`DomainError`]。
pub fn load(dir: &Path) -> Result<Option<Value>, DomainError> {
    if let Some(file) = read_json_with_recovery::<Value>(&dir.join(FILE_NAME))? {
        return Ok(Some(from_file(&file)));
    }
    if let Some(flat) = read_yaml::<Value>(&dir.join(LEGACY_FILE_NAME))? {
        return Ok(Some(migrate(dir, flat)?));
    }
    Ok(None)
}

/// 保存看板：扁平结构转成嵌套结构，旧文件先备份，再原子写入 JSON。
///
/// # Errors
/// 备份或写入失败时返回 [`DomainError`]。
pub fn save(dir: &Path, board: &Value) -> Result<(), DomainError> {
    let file = to_file(board);
    write_json_with_backup(&dir.join(FILE_NAME), &file)
}

/// 旧数据迁移：把扁平结构写成为新的 `board.json`，并返回扁平结构。
fn migrate(dir: &Path, flat: Value) -> Result<Value, DomainError> {
    let mut normalized = normalize_flat(&flat);
    backfill_times(&mut normalized);
    let file = to_file(&normalized);
    write_json_with_backup(&dir.join(FILE_NAME), &file)?;
    eprintln!(
        "[repo] 看板已迁移到 {}（一级分类 + 二级分组）",
        dir.join(FILE_NAME).display()
    );
    Ok(normalized)
}

/// 把旧任务 id 里的创建时间回填到 `createdAt`，已完成任务补上 `completedAt`。
///
/// 旧版任务 id 形如 `i<毫秒时间戳><序号>`，前 13 位十进制就是创建时刻；
/// 解析不出来的保持缺失，命令层下一次提交时再补当前时间。
fn backfill_times(board: &mut Value) {
    let Some(lanes) = board.get_mut("lanes").and_then(Value::as_array_mut) else {
        return;
    };
    for lane in lanes {
        let Some(tasks) = lane.get_mut("tasks").and_then(Value::as_array_mut) else {
            continue;
        };
        for task in tasks {
            let Some(object) = task.as_object_mut() else {
                continue;
            };
            let created = object.get("createdAt").and_then(Value::as_i64).or_else(|| {
                object
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(id_timestamp)
            });
            let Some(created) = created else {
                continue;
            };
            object.insert("createdAt".to_string(), Value::from(created));
            let done = object.get("done").and_then(Value::as_bool).unwrap_or(false);
            if done && object.get("completedAt").and_then(Value::as_i64).is_none() {
                object.insert("completedAt".to_string(), Value::from(created));
            }
        }
    }
}

/// 从 `i<毫秒时间戳><序号>` 形式的任务 id 取出创建时刻（毫秒）。
fn id_timestamp(id: &str) -> Option<i64> {
    let digits: String = id
        .trim_start_matches(|ch: char| !ch.is_ascii_digit())
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let millis: i64 = digits.get(..13)?.parse().ok()?;
    // 13 位且落在 2020–2100 之间才当作真实时间戳，避免误判测试里的短 id。
    let lower = 1_577_836_800_000;
    let upper = 4_102_444_800_000;
    (lower..upper).contains(&millis).then_some(millis)
}

/// 扁平结构 → 落盘嵌套结构。
pub fn to_file(board: &Value) -> Value {
    let lanes = board
        .get("lanes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let categories = board
        .get("categories")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let assignments = board
        .get("assignments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    // 分组 → 分类 id；悬空 id 视为未分类。
    let owner_of = |lane_id: &str| -> Option<String> {
        let id = assignments
            .iter()
            .find(|item| item.get("laneId").and_then(Value::as_str) == Some(lane_id))
            .and_then(|item| item.get("categoryId"))
            .and_then(Value::as_str)?
            .to_string();
        categories
            .iter()
            .any(|c| c.get("id").and_then(Value::as_str) == Some(id.as_str()))
            .then_some(id)
    };

    let mut groups: Vec<Value> = Vec::new();
    for category in &categories {
        let id = category
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let owned: Vec<Value> = lanes
            .iter()
            .filter(|lane| {
                owner_of(lane.get("id").and_then(Value::as_str).unwrap_or_default()).as_deref()
                    == Some(id)
            })
            .cloned()
            .collect();
        groups.push(json!({
            "id": category.get("id").cloned().unwrap_or(Value::Null),
            "name": category.get("name").cloned().unwrap_or(Value::Null),
            "color": category.get("color").cloned().unwrap_or(Value::Null),
            "folded": category.get("folded").and_then(Value::as_bool).unwrap_or(false),
            "groups": owned,
        }));
    }
    let loose: Vec<Value> = lanes
        .iter()
        .filter(|lane| {
            owner_of(lane.get("id").and_then(Value::as_str).unwrap_or_default()).is_none()
        })
        .cloned()
        .collect();
    if !loose.is_empty() {
        groups.push(json!({
            "id": UNCATEGORIZED_ID,
            "name": "未分类",
            "color": UNCATEGORIZED_COLOR,
            "folded": false,
            "groups": loose,
        }));
    }

    json!({
        "version": 2,
        "laneWidth": board.get("laneWidth").cloned().unwrap_or_else(|| json!(360)),
        "hideDone": board.get("hideDone").and_then(Value::as_bool).unwrap_or(false),
        "foldTitle": board.get("foldTitle").and_then(Value::as_bool).unwrap_or(false),
        "categories": groups,
    })
}

/// 落盘嵌套结构 → 扁平结构；不识别嵌套结构时按扁平结构原样返回（兼容旧文件）。
pub fn from_file(file: &Value) -> Value {
    let Some(categories) = file.get("categories").and_then(Value::as_array) else {
        return normalize_flat(file);
    };
    // 旧版扁平结构的 categories 是类别元数据数组，元素没有 groups 字段；
    // 新版嵌套结构另带 `version`，空分类时也能区分开。
    let nested = file.get("version").is_some()
        || categories
            .iter()
            .any(|category| category.get("groups").and_then(Value::as_array).is_some());
    if !nested {
        return normalize_flat(file);
    }

    let mut lanes: Vec<Value> = Vec::new();
    let mut metas: Vec<Value> = Vec::new();
    let mut assignments: Vec<Value> = Vec::new();
    for category in categories {
        let id = category
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let is_loose = id == UNCATEGORIZED_ID;
        if !is_loose {
            metas.push(json!({
                "id": id,
                "name": category.get("name").cloned().unwrap_or(Value::Null),
                "color": category.get("color").cloned().unwrap_or(Value::Null),
                "folded": category.get("folded").and_then(Value::as_bool).unwrap_or(false),
            }));
        }
        for lane in category
            .get("groups")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            if let Some(lane_id) = lane.get("id").and_then(Value::as_str) {
                assignments.push(json!({
                    "laneId": lane_id,
                    "categoryId": if is_loose { Value::Null } else { json!(id) },
                }));
            }
            lanes.push(lane);
        }
    }

    json!({
        "lanes": lanes,
        "laneWidth": file.get("laneWidth").cloned().unwrap_or_else(|| json!(360)),
        "hideDone": file.get("hideDone").and_then(Value::as_bool).unwrap_or(false),
        "foldTitle": file.get("foldTitle").and_then(Value::as_bool).unwrap_or(false),
        "categories": metas,
        "assignments": assignments,
    })
}

/// 把读到的旧版扁平结构整理成当前扁平结构：去掉已废弃的行数字段。
///
/// 不在这里补默认值：命令层解析时有 serde 默认，落盘却不该凭空多出用户没写过的键。
fn normalize_flat(value: &Value) -> Value {
    let mut map = value.as_object().cloned().unwrap_or_else(Map::new);
    map.remove("lines");
    if let Some(lanes) = map.get_mut("lanes").and_then(Value::as_array_mut) {
        for lane in lanes {
            if let Some(object) = lane.as_object_mut() {
                object.remove("row");
            }
        }
    }
    Value::Object(map)
}

/// 看板文件路径；测试与诊断用。
pub fn path_of(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}
