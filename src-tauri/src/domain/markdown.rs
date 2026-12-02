//! Markdown 互转：在「- 标题」文本与任务树之间双向转换。
//!
//! 模板、看板分组与今日清单共用同一套写法：每行「- 内容」或「- [ ] 内容」表示未完成，
//! 「- [x] 内容」表示已完成，行首每多两格空格就降一级；看板导入导出另加
//! `## 分组名` 标题行。解析时按行顺序重建嵌套结构，序列化时按嵌套深度缩进，
//! 因此往返转换后标题、层级与完成状态都不变（id 由调用方提供，不参与文本）。

use crate::domain::model::Id;
use crate::domain::task_tree::{DEFAULT_LANE_COLOR, Lane, MAX_TASK_DEPTH, TaskLevel, TaskNode};

/// 每一级层级对应的缩进空格数。
pub const INDENT_WIDTH: usize = 2;

/// 任务树允许的最大层级。
pub const MAX_TASK_LEVEL: u8 = MAX_TASK_DEPTH;

/// 看板导出文本的首行标题。
pub const BOARD_TITLE: &str = "# 计划任务";

/// 没有分组标题的任务归入的分组名（需求 09 的 R09-18）。
pub const DEFAULT_LANE_NAME: &str = "导入的分组";

/// 解析结果里的一行任务：标题、深度与完成状态。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedLine {
    title: String,
    depth: u8,
    done: bool,
}

impl ParsedLine {
    /// 转成带新 id 的任务节点；子任务由调用方填入。
    fn into_node(self, depth: u8, id: Id) -> TaskNode {
        TaskNode {
            id,
            title: self.title,
            done: self.done,
            level: TaskLevel::from_depth(depth),
            children: Vec::new(),
        }
    }
}

/// 解析模板与今日清单共用的任务方言，得到嵌套任务树（需求 05 的 R05-08、10 的 R10-11）。
///
/// 非任务行（标题、说明、分隔线、空行）一律忽略；缩进超过三级时压到三级；
/// 层级跳跃（如一级后直接三级）按父级加一的实际嵌套归一。id 由 `next_id` 依次提供。
pub fn parse_markdown<F>(text: &str, mut next_id: F) -> Vec<TaskNode>
where
    F: FnMut() -> Id,
{
    let lines = parse_lines(text);
    let mut cursor = 0;
    build_nodes(&lines, &mut cursor, 1, &mut next_id)
}

/// 把任务树序列化成模板与今日清单共用的方言。
///
/// 每个节点一行「- [ ] 标题」或「- [x] 标题」，按嵌套深度缩进两格；
/// 空清单返回空串，与前端 Markdown 编辑区的初始内容一致。
pub fn to_markdown(tasks: &[TaskNode]) -> String {
    let mut lines = Vec::new();
    push_markdown_with_done(tasks, 1, true, &mut lines);
    lines.join("\n")
}

/// 按是否显示已完成任务序列化任务树；过滤后保留的节点按实际输出层级缩进。
pub fn to_markdown_with_done(tasks: &[TaskNode], show_done: bool) -> String {
    let mut lines = Vec::new();
    push_markdown_with_done(tasks, 1, show_done, &mut lines);
    lines.join("\n")
}

/// 解析看板导入文本，得到分组列表（需求 09 的 R09-18）。
///
/// `## 分组名` 开一个新分组；一级标题（如导出的「# 计划任务」）只分隔内容；
/// 没有分组标题的任务归入「导入的分组」；没有任务的分组不返回。
/// 分组配色统一用默认色，名称与任务结构来自文本，id 由 `next_id` 依次提供。
pub fn parse_board_markdown<F>(text: &str, mut next_id: F) -> Vec<Lane>
where
    F: FnMut() -> Id,
{
    let mut lanes: Vec<(String, Vec<ParsedLine>)> = Vec::new();
    let mut current: Option<usize> = None;
    for raw_line in text.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if let Some(name) = parse_lane_heading(line) {
            lanes.push((name, Vec::new()));
            current = Some(lanes.len() - 1);
            continue;
        }
        if is_document_heading(line) {
            current = None;
            continue;
        }
        let Some(parsed) = parse_task_line(line) else {
            continue;
        };
        let index = match current {
            Some(index) => index,
            None => {
                lanes.push((DEFAULT_LANE_NAME.to_string(), Vec::new()));
                let index = lanes.len() - 1;
                current = Some(index);
                index
            }
        };
        lanes[index].1.push(parsed);
    }
    lanes
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(name, lines)| {
            let mut cursor = 0;
            let tasks = build_nodes(&lines, &mut cursor, 1, &mut next_id);
            Lane {
                id: next_id(),
                name,
                color: DEFAULT_LANE_COLOR.to_string(),
                folded: false,
                tasks,
            }
        })
        .collect()
}

/// 把看板分组序列化成包含全部任务的导出文本（需求 09 的 R09-19）。
///
/// 首行固定为「# 计划任务」，每个分组一行「## 分组名」加组内任务；
/// 没有分组时仍返回首行标题。
pub fn to_board_markdown(lanes: &[Lane]) -> String {
    to_board_markdown_with_done(lanes, true)
}

/// 把看板分组序列化成导出文本，可选择是否包含已完成任务。
///
/// 不包含已完成任务时，已完成节点及其后代均不会写出；空分组保留，
/// 以保持导入后分组结构与看板一致。
pub fn to_board_markdown_with_done(lanes: &[Lane], include_done: bool) -> String {
    let mut lines = vec![BOARD_TITLE.to_string(), String::new()];
    for lane in lanes {
        lines.push(format!("## {}", lane.name));
        push_markdown_with_done(&lane.tasks, 1, include_done, &mut lines);
        lines.push(String::new());
    }
    lines.join("\n").trim_end().to_string()
}

/// 把文本里的任务行解析成扁平列表，丢掉非任务行。
fn parse_lines(text: &str) -> Vec<ParsedLine> {
    text.split('\n')
        .filter_map(|line| parse_task_line(line.trim_end_matches('\r')))
        .collect()
}

/// 解析一行任务：返回深度、完成状态与标题；不是任务行时返回 `None`。
///
/// 行首空格按 1 计、制表符按 [`INDENT_WIDTH`] 计；`- ` 或 `* ` 之后可以跟
/// `[ ]`、`[x]`、`[X]`；标题去掉首尾空白后为空则不算任务行。
fn parse_task_line(line: &str) -> Option<ParsedLine> {
    let mut index = 0;
    let mut indent = 0;
    let bytes = line.as_bytes();
    while index < bytes.len() {
        match bytes[index] {
            b' ' => indent += 1,
            b'\t' => indent += INDENT_WIDTH,
            _ => break,
        }
        index += 1;
    }
    let rest = &line[index..];
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    let after_marker = chars.as_str();
    if !after_marker.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let mut body = after_marker.trim_start();
    let mut done = false;
    if let Some(inner) = body.strip_prefix('[') {
        let mut inner_chars = inner.chars();
        let state = inner_chars.next()?;
        let closing = inner_chars.next();
        if matches!(state, ' ' | 'x' | 'X') && closing == Some(']') {
            done = state != ' ';
            body = inner_chars.as_str();
        }
    }
    let title = body.trim();
    if title.is_empty() {
        return None;
    }
    let depth = (indent / INDENT_WIDTH) as u8 + 1;
    Some(ParsedLine {
        title: title.to_string(),
        depth: depth.min(MAX_TASK_LEVEL),
        done,
    })
}

/// 把扁平任务行按深度递归组装成嵌套任务树。
///
/// 每条任务都是当前深度下的兄弟；遇到更浅的行就交回上一层。
fn build_nodes<F>(
    lines: &[ParsedLine],
    cursor: &mut usize,
    depth: u8,
    next_id: &mut F,
) -> Vec<TaskNode>
where
    F: FnMut() -> Id,
{
    let mut nodes = Vec::new();
    while let Some(line) = lines.get(*cursor) {
        if line.depth < depth {
            break;
        }
        let line = line.clone();
        *cursor += 1;
        let mut node = line.into_node(depth, next_id());
        node.children = build_nodes(lines, cursor, depth + 1, next_id);
        nodes.push(node);
    }
    nodes
}

/// 按导出选项递归写任务；过滤已完成父项后，将保留的后代提升到有效层级。
fn push_markdown_with_done(
    tasks: &[TaskNode],
    depth: u8,
    include_done: bool,
    lines: &mut Vec<String>,
) {
    for task in tasks {
        if !include_done && task.done {
            continue;
        }
        let shown_depth = depth.min(MAX_TASK_LEVEL);
        let indent = " ".repeat(usize::from(shown_depth - 1) * INDENT_WIDTH);
        let mark = if task.done { 'x' } else { ' ' };
        lines.push(format!("{indent}- [{mark}] {}", task.title));
        push_markdown_with_done(&task.children, depth + 1, include_done, lines);
    }
}

/// 解析分组标题行「## 名称」；名称为空时不算分组标题。
fn parse_lane_heading(line: &str) -> Option<String> {
    let rest = line.strip_prefix("##")?;
    if !rest.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let name = rest.trim();
    if name.is_empty() {
        return None;
    }
    Some(name.to_string())
}

/// 判断是不是一级文档标题（如「# 计划任务」）。
fn is_document_heading(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('#') else {
        return false;
    };
    rest.chars().next().is_some_and(char::is_whitespace)
}
