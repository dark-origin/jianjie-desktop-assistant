//! 任务树：计划看板与今日清单共用的分层任务结构，最多三级。

use serde::{Deserialize, Serialize};

use crate::domain::model::Id;

/// 任务层级，最多三级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskLevel {
    /// 一级。
    First,
    /// 二级。
    Second,
    /// 三级。
    Third,
}

/// 一个任务节点；子任务按显示顺序排列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskNode {
    /// 任务标识。
    pub id: Id,
    /// 任务标题，最多 80 字。
    pub title: String,
    /// 是否已完成。
    pub done: bool,
    /// 层级。
    pub level: TaskLevel,
    /// 子任务。
    pub children: Vec<TaskNode>,
}

/// 看板里的一个分组；每个分组自带一份任务树。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    /// 分组标识。
    pub id: Id,
    /// 分组名称，最多 24 字。
    pub name: String,
    /// 分组配色（六选一）。
    pub color: String,
    /// 是否折叠。
    pub folded: bool,
    /// 分组内的任务。
    pub tasks: Vec<TaskNode>,
}
