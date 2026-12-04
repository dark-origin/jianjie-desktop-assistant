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

/// 导入结果里的一个类别分区：类别名与它名下的分组。
///
/// `category` 为 `None` 表示「未分类」（需求 09 的 R09-27）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardSection {
    /// 类别名称；`None` 表示未分类。
    pub category: Option<String>,
    /// 该类别名下的分组，按文本顺序。
    pub lanes: Vec<Lane>,
}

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

/// 解析中的分组：名称与未组装的任务行。
struct DraftLane {
    name: String,
    lines: Vec<ParsedLine>,
}

/// 解析中的类别分区。
struct DraftSection {
    category: Option<String>,
    lanes: Vec<DraftLane>,
}

/// 解析看板导入文本，得到按类别分区的分组列表（需求 09 的 R09-18、R09-27）。
///
/// `# 类别名`（一级标题，非导出首行）开一个新类别分区；`## 分组名` 开一个新分组，
/// 归入当前类别；没有类别标题的分组归入「未分类」分区；一级标题为文档首行
/// [`BOARD_TITLE`] 或其它普通一级标题时只分隔内容，不开类别；
/// 没有任务的分组不保留。
pub fn parse_board_sections<F>(text: &str, mut next_id: F) -> Vec<BoardSection>
where
    F: FnMut() -> Id,
{
    let mut sections: Vec<DraftSection> = Vec::new();
    let mut current_section: Option<usize> = None;
    let mut current_lane: Option<(usize, usize)> = None;
    for raw_line in text.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if let Some(name) = parse_category_heading(line) {
            sections.push(DraftSection {
                category: Some(name),
                lanes: Vec::new(),
            });
            current_section = Some(sections.len() - 1);
            current_lane = None;
            continue;
        }
        if is_document_heading(line) {
            // 一级文档标题只分隔内容：之后的分组回到未分类，除非又有类别标题。
            current_section = None;
            current_lane = None;
            continue;
        }
        if let Some(name) = parse_lane_heading(line) {
            let section_index = ensure_section(&mut sections, &mut current_section);
            sections[section_index].lanes.push(DraftLane {
                name,
                lines: Vec::new(),
            });
            current_lane = Some((section_index, sections[section_index].lanes.len() - 1));
            continue;
        }
        let Some(parsed) = parse_task_line(line) else {
            continue;
        };
        let (section_index, lane_index) = match current_lane {
            Some(indexes) => indexes,
            None => {
                let section_index = ensure_section(&mut sections, &mut current_section);
                sections[section_index].lanes.push(DraftLane {
                    name: DEFAULT_LANE_NAME.to_string(),
                    lines: Vec::new(),
                });
                let indexes = (section_index, sections[section_index].lanes.len() - 1);
                current_lane = Some(indexes);
                indexes
            }
        };
        sections[section_index].lanes[lane_index].lines.push(parsed);
    }
    sections
        .into_iter()
        .map(|section| BoardSection {
            category: section.category,
            lanes: section
                .lanes
                .into_iter()
                .filter(|lane| !lane.lines.is_empty())
                .map(|mut lane| {
                    let mut cursor = 0;
                    let lines = std::mem::take(&mut lane.lines);
                    Lane {
                        id: next_id(),
                        name: lane.name,
                        color: DEFAULT_LANE_COLOR.to_string(),
                        folded: false,
                        tasks: build_nodes(&lines, &mut cursor, 1, &mut next_id),
                    }
                })
                .collect(),
        })
        .filter(|section| !section.lanes.is_empty())
        .collect()
}

/// 拿到当前分区下标：没有就新开一个「未分类」分区。
fn ensure_section(sections: &mut Vec<DraftSection>, current_section: &mut Option<usize>) -> usize {
    match *current_section {
        Some(index) => index,
        None => {
            sections.push(DraftSection {
                category: None,
                lanes: Vec::new(),
            });
            let index = sections.len() - 1;
            *current_section = Some(index);
            index
        }
    }
}

/// 解析看板导入文本，得到平铺的分组列表（兼容旧调用方，需求 09 的 R09-18）。
pub fn parse_board_markdown<F>(text: &str, next_id: F) -> Vec<Lane>
where
    F: FnMut() -> Id,
{
    let mut remaining = Some(next_id);
    parse_board_sections(text, move || {
        let mut inner = remaining.take().expect("next_id 被重复借用");
        let id = inner();
        remaining = Some(inner);
        id
    })
    .into_iter()
    .flat_map(|section| section.lanes)
    .collect()
}

/// 把看板分组序列化成包含全部任务的导出文本（需求 09 的 R09-19）。
///
/// 首行固定为「# 计划任务」，每个分组一行「## 分组名」加组内任务；
/// 没有分组时仍返回首行标题。
pub fn to_board_markdown(lanes: &[Lane]) -> String {
    to_board_markdown_with_done(lanes, true)
}

/// 把带类别的看板序列化成导出文本（需求 09 的 R09-27）。
///
/// 每个非未分类分区先写「# 类别名」，再写它名下各分组的「## 分组名」与任务；
/// 未分类分组的「## 分组名」直接跟在文档标题后面。分区为空时与
/// [`to_board_markdown_with_done`] 输出一致。
pub fn to_board_markdown_sections(
    sections: &[(Option<String>, Vec<Lane>)],
    include_done: bool,
) -> String {
    let mut lines = vec![BOARD_TITLE.to_string(), String::new()];
    for (category, lanes) in sections {
        if let Some(name) = category {
            lines.push(format!("# {name}"));
            lines.push(String::new());
        }
        for lane in lanes {
            lines.push(format!("## {}", lane.name));
            push_markdown_with_done(&lane.tasks, 1, include_done, &mut lines);
            lines.push(String::new());
        }
    }
    lines.join("\n").trim_end().to_string()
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

/// 解析类别标题行「# 名称」；文档首行标题（如「# 计划任务」）不算类别。
fn parse_category_heading(line: &str) -> Option<String> {
    if line == BOARD_TITLE {
        return None;
    }
    let rest = line.strip_prefix('#')?;
    if rest.starts_with('#') || !rest.chars().next().is_some_and(char::is_whitespace) {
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
