/**
 * Markdown 方言的解析与序列化。
 *
 * 方言只有三条规则：每行以 `- `、`- [ ] `、`- [x] ` 或 `* ` 开头算一条任务；
 * 行首每缩进两格降一级，最多三级；`## 分组名` 开一个新分组，`---` 等分隔线忽略。
 * 今日模板、看板分组、看板导入导出共用这一份实现。
 */
import { MAX_TASK_DEPTH } from '../../api/contract';
import type { TaskItem, TaskLevel } from '../../api/types';
import { createTaskId } from './task-ops';

/** 看板分组 Markdown 的解析结果，分组名与组内任务。 */
export interface ParsedLane {
  name: string;
  tasks: TaskItem[];
}

/**
 * 解析任务行：返回缩进层级、完成状态与标题；不是任务行时返回 `null`。
 * 制表符按两个空格计，超过三级的缩进压到三级。
 */
function parseTaskLine(line: string): { level: TaskLevel; done: boolean; title: string } | null {
  const matched = /^([ \t]*)[-*]\s+(?:\[([ xX])\]\s*)?(.*)$/.exec(line);
  if (!matched) {
    return null;
  }
  const indent = matched[1].replace(/\t/g, '  ').length;
  const title = matched[3].trim();
  if (title.length === 0) {
    return null;
  }
  return {
    level: Math.min(MAX_TASK_DEPTH, Math.floor(indent / 2) + 1) as TaskLevel,
    done: matched[2] !== undefined && matched[2].toLowerCase() === 'x',
    title,
  };
}

/** 把一条任务序列化为方言里的一行，缩进两格表示降一级。 */
function formatTaskLine(task: TaskItem): string {
  return `${'  '.repeat(task.level - 1)}- [${task.done ? 'x' : ' '}] ${task.title}`;
}

/**
 * 解析一段任务清单文本，按出现顺序得到扁平任务数组。
 * 非任务行（标题、说明、分隔线、空行）一律忽略。
 *
 * @param text Markdown 文本
 * @returns 新生成 id 的任务数组
 */
export function parseMarkdown(text: string): TaskItem[] {
  const tasks: TaskItem[] = [];
  for (const line of text.split(/\r?\n/)) {
    const parsed = parseTaskLine(line);
    if (parsed) {
      tasks.push({ id: createTaskId(), ...parsed });
    }
  }
  return tasks;
}

/**
 * 把任务数组序列化为 Markdown 文本，每行一条，按层级缩进。
 *
 * @param items 任务清单
 * @returns 以 `\n` 连接的文本；空清单返回空串
 */
export function toMarkdown(items: readonly TaskItem[]): string {
  return items.map(formatTaskLine).join('\n');
}

/**
 * 解析看板导入文本：`## 分组名` 开一个新分组，任务行归入当前分组。
 * 没有分组标题的任务归入「导入的分组」；没有任务的分组不返回。
 *
 * @param text Markdown 文本
 * @returns 解析出的分组列表；没有任何任务时返回空数组
 */
export function parseBoardMarkdown(text: string): ParsedLane[] {
  const lanes: ParsedLane[] = [];
  let current: ParsedLane | null = null;
  for (const line of text.split(/\r?\n/)) {
    const heading = /^##\s+(.+?)\s*$/.exec(line);
    if (heading) {
      const name = heading[1].trim();
      current = { name: name.length > 0 ? name : '导入的分组', tasks: [] };
      lanes.push(current);
      continue;
    }
    // 一级标题（如导出的「# 计划任务」）只分隔内容，不作为分组。
    if (/^#\s+/.test(line)) {
      current = null;
      continue;
    }
    const parsed = parseTaskLine(line);
    if (!parsed) {
      continue;
    }
    if (!current) {
      current = { name: '导入的分组', tasks: [] };
      lanes.push(current);
    }
    current.tasks.push({ id: createTaskId(), ...parsed });
  }
  return lanes.filter((lane) => lane.tasks.length > 0);
}

/**
 * 把整块看板序列化为导出文本：首行 `# 计划任务`，每个分组一个 `## 分组名`。
 *
 * @param lanes 分组列表，按显示顺序给出分组名与组内任务
 * @returns 以 `\n` 连接的文本；没有分组时仍返回首行标题
 */
export function toBoardMarkdown(
  lanes: readonly { name: string; tasks: readonly TaskItem[] }[],
): string {
  const lines: string[] = ['# 计划任务', ''];
  for (const lane of lanes) {
    lines.push(`## ${lane.name}`);
    for (const task of lane.tasks) {
      lines.push(formatTaskLine(task));
    }
    lines.push('');
  }
  return lines.join('\n').trimEnd();
}
