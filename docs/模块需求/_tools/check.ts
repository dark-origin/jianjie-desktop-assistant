#!/usr/bin/env bun
/**
 * @file 模块需求文档结构检查器。
 *
 * 逐个读取 `docs/模块需求/` 下的 Markdown，检查文件名齐全性、二级标题结构、
 * mermaid 图的数量与写法、图片引用、禁用词、covers 动作覆盖和内容下限。
 * 零外部依赖，只使用 Bun 内置能力与 Node 兼容模块。
 *
 * 用法：bun docs/模块需求/_tools/check.ts [NN ...] [--dir 目录]
 */

import { readdir } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import path from 'node:path';

/** 11 份模块需求文档的文件名，顺序即检查顺序。 */
export const DOC_NAMES: readonly string[] = [
  '00-模块总览.md',
  '01-托盘任务栏与窗口.md',
  '02-设置中心.md',
  '03-提醒管理.md',
  '04-内容库.md',
  '05-今日任务模板.md',
  '06-提醒调度.md',
  '07-提醒页面与提示条.md',
  '08-健康锁屏.md',
  '09-计划任务看板.md',
  '10-今日任务.md',
];

/** 01 到 10 共用的二级标题，文字和顺序都必须逐字一致。 */
export const MODULE_H2: readonly string[] = [
  '1. 这个模块是做什么的',
  '2. 界面长什么样',
  '3. 怎么操作',
  '4. 背后怎么运转',
  '5. 细节规则',
  '6. 做完后怎么检查',
  '7. 小词典',
];

/** 00 模块总览专用的二级标题。 */
export const OVERVIEW_H2: readonly string[] = [
  '1. 这个软件是做什么的',
  '2. 一共有哪些模块',
  '3. 界面清单',
  '4. 模块之间怎么配合',
  '5. 一天的使用过程',
  '6. 原型现状',
  '7. 怎么读这些文档',
];

/** 正文里不允许出现的词，命中一个就算一个问题。 */
export const BANNED_WORDS: readonly string[] = (
  '组件 渲染 回调 监听器 句柄 DOM CSS 异步 持久化 回滚 脏数据 脏状态 级联 幂等 ' +
  '前端 后端 接口 API 路由 缓存 线程 进程 数据库 中间件 变量 函数 形参 实参 ' +
  '字段 对象 算法 数据结构 状态机 框架 内存 编译 脚本 正则 表达式 栈 队列 ' +
  '模块化 解耦 迭代 赋值 初始化 阻塞 链路 闭环 粒度 维度 序列化 标识符 主键 外键'
).split(/\s+/);

/**
 * 交互原型的本地路径，只读不写。
 *
 * 用途：从原型源码里提取全部动作名（data-act 和 case 分支），
 * 用来核对 11 份文档的 covers 是否覆盖了所有动作。
 */
export const PROTOTYPE_HTML =
  'C:/Users/n0tf0/AppData/Roaming/Open Design/namespaces/release-stable-win/data/projects/e72eab1d-9493-4ab6-b3f1-f4ffe2752192/index.html';

/** 一条检查问题，行号 0 表示整份文件或全局性问题。 */
export interface Issue {
  file: string;
  line: number;
  message: string;
}

/** 文档里的一行，带上它在围栏代码块里的角色。 */
interface DocLine {
  no: number;
  text: string;
  /** fence：围栏标记行；code：围栏内部行；text：正文。 */
  kind: 'text' | 'fence' | 'code';
  lang: string;
  block: number;
}

/** 一个围栏代码块（这里只保留 mermaid 块）。 */
interface MermaidBlock {
  lang: string;
  startLine: number;
  endLine: number;
  lines: DocLine[];
}

/** 单份文档的统计数据，用于最后的汇总输出。 */
interface DocStats {
  images: number;
  flowcharts: number;
  sequences: number;
}

/** 解析后的文档。 */
interface ParsedDoc {
  lines: DocLine[];
  blocks: MermaidBlock[];
  /** 没有闭合的围栏起始行。 */
  unclosed: DocLine[];
}

/** 命令行选项。 */
interface Options {
  dir: string;
  docNos: string[];
}

/**
 * 按编号取一份文档需要达到的下限。
 *
 * @param docNo 两位文档编号，例如 `09`。
 * @returns 流程图、时序图、截图的最少数量。
 */
function minimumsOf(docNo: string): DocStats {
  if (docNo === '00') return { flowcharts: 3, sequences: 2, images: 4 };
  if (docNo === '06') return { flowcharts: 2, sequences: 2, images: 2 };
  return { flowcharts: 2, sequences: 1, images: 5 };
}

/**
 * 把源码切成带围栏标记的行，并单独收集 mermaid 代码块。
 *
 * @param source 文档全文。
 * @returns 行列表、mermaid 块列表和未闭合围栏。
 */
function parseLines(source: string): ParsedDoc {
  const lines: DocLine[] = [];
  const blocks: MermaidBlock[] = [];
  const unclosed: DocLine[] = [];
  let fenceChar = '';
  let fenceLang = '';
  let blockIndex = -1;

  source.split(/\r?\n/).forEach((text, index) => {
    const no = index + 1;
    const trimmed = text.trim();
    if (!fenceChar) {
      const open = trimmed.match(/^(`{3,}|~{3,})\s*([^\s`]*)/);
      if (open) {
        fenceChar = open[1][0];
        fenceLang = open[2].toLowerCase();
        blockIndex = blocks.length;
        blocks.push({ lang: fenceLang, startLine: no, endLine: no, lines: [] });
        lines.push({ no, text, kind: 'fence', lang: fenceLang, block: blockIndex });
        return;
      }
      lines.push({ no, text, kind: 'text', lang: '', block: -1 });
      return;
    }
    if (trimmed.startsWith(fenceChar.repeat(3))) {
      blocks[blockIndex].endLine = no;
      lines.push({ no, text, kind: 'fence', lang: fenceLang, block: blockIndex });
      fenceChar = '';
      fenceLang = '';
      blockIndex = -1;
      return;
    }
    const line: DocLine = { no, text, kind: 'code', lang: fenceLang, block: blockIndex };
    lines.push(line);
    blocks[blockIndex].lines.push(line);
  });

  if (fenceChar) {
    unclosed.push({ no: blocks[blockIndex].startLine, text: '', kind: 'fence', lang: fenceLang, block: blockIndex });
  }
  return { lines, blocks: blocks.filter((block) => block.lang === 'mermaid'), unclosed };
}

/**
 * 取出一段从指定标题开始、到下一个同级或更高级标题为止的正文。
 *
 * @param lines 全文行列表。
 * @param heading 标题原文，例如 `### 5.2 规则清单`。
 * @returns 标题之后的行；找不到标题时返回空数组。
 */
function sectionLines(lines: DocLine[], heading: string): DocLine[] {
  const level = (heading.match(/^#+/) ?? ['#'])[0].length;
  const start = lines.findIndex((line) => line.kind === 'text' && line.text.trim() === heading);
  if (start < 0) return [];
  const out: DocLine[] = [];
  for (let i = start + 1; i < lines.length; i++) {
    const line = lines[i];
    if (line.kind === 'text') {
      const head = line.text.match(/^(#{1,6})\s/);
      if (head && head[1].length <= level) break;
    }
    out.push(line);
  }
  return out;
}

/**
 * 数一张表格的数据行数，跳过表头行和分隔行。
 *
 * @param lines 区块内的行。
 * @returns 数据行数量。
 */
function countTableRows(lines: DocLine[]): number {
  let headerSeen = false;
  let count = 0;
  for (const line of lines) {
    if (line.kind !== 'text') continue;
    const text = line.text.trim();
    if (!text.startsWith('|')) continue;
    if (!headerSeen) {
      headerSeen = true;
      continue;
    }
    if (/^\|[\s:|-]+\|$/.test(text)) continue;
    count++;
  }
  return count;
}

/**
 * 检查二级标题的文字和顺序。
 *
 * @param name 文件名。
 * @param docNo 两位编号。
 * @param parsed 解析结果。
 * @param add 登记问题的回调。
 */
function checkHeadings(name: string, docNo: string, parsed: ParsedDoc, add: AddIssue): void {
  const expected = docNo === '00' ? OVERVIEW_H2 : MODULE_H2;
  const actual = parsed.lines.filter((line) => line.kind === 'text' && line.text.startsWith('## '));
  for (let i = 0; i < Math.max(expected.length, actual.length); i++) {
    const want = expected[i];
    const got = actual[i];
    if (want && got && got.text.trim() === `## ${want}`) continue;
    if (want && !got) {
      add(name, 0, `缺少二级标题「${want}」`);
      continue;
    }
    if (!want && got) {
      add(name, got.no, `多出二级标题「${got.text.trim().replace(/^##\s*/, '')}」`);
      continue;
    }
    add(name, got.no, `二级标题第 ${i + 1} 个应为「${want}」，实际为「${got.text.trim().replace(/^##\s*/, '')}」`);
  }
}

/**
 * 数流程图的节点个数：统计带形状的 id 定义和连线两端出现的 id。
 *
 * @param lines 代码块内的行。
 * @returns 去重后的节点数量。
 */
function countFlowchartNodes(lines: DocLine[]): number {
  const ids = new Set<string>();
  for (const line of lines) {
    const text = line.text.trim();
    if (!text || text.startsWith('%%')) continue;
    for (const match of text.matchAll(/([A-Za-z_][A-Za-z0-9_-]*)\s*(?:\[|\(|\{)/g)) ids.add(match[1]);
    if (!/-->|---/.test(text)) continue;
    for (const part of text.replace(/\|[^|]*\|/g, ' ').split(/-->|---/)) {
      const id = part.trim().match(/^([A-Za-z_][A-Za-z0-9_-]*)/);
      if (id) ids.add(id[1]);
    }
  }
  return ids.size;
}

/**
 * 数时序图里出现过的参与者名字。
 *
 * @param lines 代码块内的行。
 * @returns 去重后的参与者数量。
 */
function countSequenceParticipants(lines: DocLine[]): number {
  const names = new Set<string>();
  for (const line of lines) {
    const text = line.text.trim();
    if (!text || text.startsWith('%%')) continue;
    const declared = text.match(/^(?:participant|actor)\s+(.+?)(?:\s+as\s+|$)/);
    if (declared) {
      names.add(declared[1].trim());
      continue;
    }
    const message = text.match(/^([^\s:>-]+)\s*(?:-->>|->>|--x|-x|->|-->)\s*([^\s:]+)\s*:/);
    if (message) {
      names.add(message[1]);
      names.add(message[2]);
    }
  }
  return names.size;
}

/**
 * 找出没有带 |文字| 的连线。
 *
 * @param lines 代码块内的行。
 * @returns 有问题的行文本。
 */
function findUnlabeledEdges(lines: DocLine[]): string[] {
  const problems: string[] = [];
  for (const line of lines) {
    const text = line.text.trim();
    if (!text || text.startsWith('%%')) continue;
    if (/^(classDef|class|style|linkStyle|subgraph|end|direction|click)\b/.test(text)) continue;
    for (const arrow of text.matchAll(/-->|---/g)) {
      const rest = text.slice(arrow.index! + arrow[0].length).trimStart();
      if (!rest.startsWith('|')) problems.push(text);
    }
  }
  return [...new Set(problems)];
}

type AddIssue = (file: string, line: number, message: string) => void;

/**
 * 检查单个 mermaid 代码块的图题、解释和内部写法。
 *
 * @param name 文件名。
 * @param docNo 两位编号。
 * @param parsed 解析结果。
 * @param block 代码块。
 * @param expectedIndex 期望的图号序号，从 1 开始。
 * @param add 登记问题的回调。
 */
function checkBlock(
  name: string,
  docNo: string,
  parsed: ParsedDoc,
  block: MermaidBlock,
  expectedIndex: number,
  add: AddIssue,
): void {
  const head = block.lines.find((line) => line.text.trim());
  const type = head ? head.text.trim().split(/\s+/)[0] : '';
  if (type !== 'flowchart' && type !== 'sequenceDiagram') {
    add(name, block.startLine, `图类型「${type || '空'}」不受支持，只允许 flowchart 和 sequenceDiagram`);
  }

  const openIndex = parsed.lines.findIndex((line) => line.no === block.startLine);
  let prev = openIndex - 1;
  while (prev >= 0 && !parsed.lines[prev].text.trim()) prev--;
  const caption = prev >= 0 ? parsed.lines[prev] : undefined;
  const match = caption?.text.trim().match(/^\*\*图 (\d+)-(\d+)：(.+)\*\*$/);
  if (!caption || !match) {
    add(name, block.startLine, `代码块前缺少图题，应写成「**图 ${docNo}-${expectedIndex}：标题**」`);
  } else if (match[1] !== docNo) {
    add(name, caption.no, `图题编号 ${match[1]} 与文档编号 ${docNo} 不一致`);
  } else if (Number(match[2]) !== expectedIndex) {
    add(name, caption.no, `图号应为 ${docNo}-${expectedIndex}，实际为 ${docNo}-${match[2]}`);
  }

  // 图题和解释之间可能夹着一张截图，找解释时跳过空行和图片引用行
  const closeIndex = parsed.lines.findIndex((line) => line.no === block.endLine);
  let next = closeIndex + 1;
  while (next < parsed.lines.length) {
    const candidate = parsed.lines[next];
    const text = candidate.text.trim();
    if (!text || (candidate.kind === 'text' && /^!\[[^\]]*\]\(images\/[^)]+\)$/.test(text))) {
      next++;
      continue;
    }
    break;
  }
  const follow = parsed.lines[next];
  if (!follow || follow.kind !== 'text' || !follow.text.trim().startsWith('这张图讲的是：')) {
    add(name, block.endLine, '代码块后缺少以「这张图讲的是：」开头的解释');
  }

  const bad = block.lines.filter((line) => /[;#]/.test(line.text));
  for (const line of bad) add(name, line.no, '图形代码里不允许出现半角分号或井号');
  if (type === 'flowchart') {
    for (const text of findUnlabeledEdges(block.lines)) {
      add(name, block.lines.find((line) => line.text.trim() === text)!.no, `连线缺少文字：${text}`);
    }
  }

  const nodes = type === 'sequenceDiagram' ? countSequenceParticipants(block.lines) : countFlowchartNodes(block.lines);
  if (nodes > 15) add(name, block.startLine, `图形里有 ${nodes} 个节点或参与者，超过 15 个`);
}

/**
 * 检查全部 mermaid 代码块的类型、数量和写法，并返回分类计数。
 *
 * @param name 文件名。
 * @param docNo 两位编号。
 * @param parsed 解析结果。
 * @param add 登记问题的回调。
 * @returns 流程图与时序图数量。
 */
function checkCharts(name: string, docNo: string, parsed: ParsedDoc, add: AddIssue): DocStats {
  const stats: DocStats = { images: 0, flowcharts: 0, sequences: 0 };
  parsed.blocks.forEach((block, index) => {
    const head = block.lines.find((line) => line.text.trim());
    const type = head ? head.text.trim().split(/\s+/)[0] : '';
    if (type === 'flowchart') stats.flowcharts++;
    if (type === 'sequenceDiagram') stats.sequences++;
    checkBlock(name, docNo, parsed, block, index + 1, add);
  });

  const need = minimumsOf(docNo);
  if (stats.flowcharts < need.flowcharts) {
    add(name, 0, `流程图只有 ${stats.flowcharts} 张，至少需要 ${need.flowcharts} 张`);
  }
  if (stats.sequences < need.sequences) {
    add(name, 0, `时序图只有 ${stats.sequences} 张，至少需要 ${need.sequences} 张`);
  }
  return stats;
}

/**
 * 收集正文里的图片引用，围栏代码块内的不算。
 *
 * @param parsed 解析结果。
 * @returns 每张图片的文件名与所在行号。
 */
function imageRefs(parsed: ParsedDoc): Array<{ name: string; line: number }> {
  const refs: Array<{ name: string; line: number }> = [];
  for (const line of parsed.lines) {
    if (line.kind !== 'text') continue;
    for (const match of line.text.matchAll(/!\[[^\]]*\]\(images\/([^)\s]+)\)/g)) {
      refs.push({ name: match[1], line: line.no });
    }
  }
  return refs;
}

/**
 * 检查图片引用是否存在、文件名是否为 ASCII。
 *
 * @param dir 文档目录。
 * @param name 文件名。
 * @param docNo 两位编号。
 * @param parsed 解析结果。
 * @param add 登记问题的回调。
 * @returns 本文档的图片引用列表。
 */
async function checkImages(
  dir: string,
  name: string,
  docNo: string,
  parsed: ParsedDoc,
  add: AddIssue,
): Promise<Array<{ name: string; line: number }>> {
  const refs = imageRefs(parsed);
  for (const ref of refs) {
    if (!/^[\x21-\x7e]+$/.test(ref.name)) {
      add(name, ref.line, `图片文件名包含非 ASCII 字符：${ref.name}`);
    }
    if (!existsSync(path.join(dir, 'images', ref.name))) {
      add(name, ref.line, `图片文件不存在：images/${ref.name}`);
    }
  }
  const own = refs.filter((ref) => path.basename(ref.name).startsWith(`${docNo}-`)).length;
  const need = minimumsOf(docNo).images;
  if (own < need) add(name, 0, `截图只有 ${own} 张，至少需要 ${need} 张（文件名以 ${docNo}- 开头）`);
  return refs;
}

/**
 * 去掉 HTML 注释后逐行返回正文，围栏代码块的行返回空串。
 *
 * @param parsed 解析结果。
 * @returns 行号到可检查文本的映射。
 */
function plainText(parsed: ParsedDoc): Map<number, string> {
  const out = new Map<number, string>();
  let inComment = false;
  for (const line of parsed.lines) {
    if (line.kind !== 'text') continue;
    let rest = line.text;
    let text = '';
    while (rest.length > 0) {
      if (inComment) {
        const end = rest.indexOf('-->');
        if (end < 0) {
          rest = '';
          break;
        }
        inComment = false;
        rest = rest.slice(end + 3);
        continue;
      }
      const start = rest.indexOf('<!--');
      if (start < 0) {
        text += rest;
        break;
      }
      text += rest.slice(0, start);
      inComment = true;
      rest = rest.slice(start + 4);
    }
    out.set(line.no, text);
  }
  return out;
}

/**
 * 检查禁用词。
 *
 * @param name 文件名。
 * @param parsed 解析结果。
 * @param add 登记问题的回调。
 */
function checkBannedWords(name: string, parsed: ParsedDoc, add: AddIssue): void {
  for (const [lineNo, text] of plainText(parsed)) {
    for (const word of BANNED_WORDS) {
      if (text.includes(word)) add(name, lineNo, `出现禁用词「${word}」`);
    }
  }
}

/**
 * 检查规则清单、检查清单、小词典的行数下限。
 *
 * @param name 文件名。
 * @param parsed 解析结果。
 * @param add 登记问题的回调。
 */
function checkContent(name: string, parsed: ParsedDoc, add: AddIssue): void {
  const rules = countTableRows(sectionLines(parsed.lines, '### 5.2 规则清单'));
  if (rules < 8) add(name, 0, `规则清单只有 ${rules} 行，至少需要 8 行`);

  const checks = sectionLines(parsed.lines, '## 6. 做完后怎么检查').filter(
    (line) => line.kind === 'text' && line.text.trim().startsWith('- [ ]'),
  ).length;
  if (checks < 8) add(name, 0, `检查清单只有 ${checks} 条，至少需要 8 条`);

  const words = countTableRows(sectionLines(parsed.lines, '## 7. 小词典'));
  if (words < 3) add(name, 0, `小词典只有 ${words} 行，至少需要 3 行`);
}

/**
 * 从文档里取 covers 注释里的动作名，取最后一条 covers 注释。
 *
 * @param source 文档全文。
 * @returns 动作名数组。
 */
function extractCovers(source: string): string[] {
  const matches = [...source.matchAll(/<!--\s*covers:\s*([^>]*?)-->/g)];
  if (matches.length === 0) return [];
  return matches[matches.length - 1][1]
    .split(/[,，]/)
    .map((item) => item.trim())
    .filter(Boolean);
}

/**
 * 从原型源码里提取全部动作名。
 *
 * @returns 动作名集合。
 */
async function prototypeActs(): Promise<Set<string>> {
  const file = Bun.file(PROTOTYPE_HTML);
  if (!(await file.exists())) throw new Error(`找不到原型文件：${PROTOTYPE_HTML}`);
  const html = await file.text();
  const acts = new Set<string>();
  for (const match of html.matchAll(/data-act=["']([a-z0-9-]+)/g)) acts.add(match[1]);
  for (const match of html.matchAll(/act:\s*'([a-z0-9-]+)'/g)) acts.add(match[1]);
  return acts;
}

/**
 * 检查目录里有没有不属于清单的 Markdown 文件；缺文件由逐份检查的报告负责。
 *
 * @param dir 文档目录。
 * @param add 登记问题的回调。
 */
async function checkDocumentSet(dir: string, add: AddIssue): Promise<void> {
  let entries: string[] = [];
  try {
    entries = await readdir(dir);
  } catch (error) {
    add('.', 0, `目录读取失败：${String(error)}`);
    return;
  }
  for (const entry of entries) {
    if (entry.endsWith('.md') && !DOC_NAMES.includes(entry)) add(entry, 0, '不属于清单里的文档文件名');
  }
}

/**
 * 全量模式：核对每份文档的 covers 并集是否覆盖原型的全部动作名。
 *
 * @param coverMap 文档名到动作名数组的映射。
 * @param add 登记问题的回调。
 */
async function checkCovers(coverMap: Map<string, string[]>, add: AddIssue): Promise<void> {
  const covered = new Set<string>();
  for (const acts of coverMap.values()) for (const act of acts) covered.add(act);
  const all = await prototypeActs();
  for (const act of [...all].sort()) {
    if (!covered.has(act)) add('covers', 0, `动作「${act}」没有被任何文档覆盖`);
  }
}

/**
 * 全量模式：核对 images 目录里的每个文件都被至少一份文档引用。
 *
 * @param dir 文档目录。
 * @param used 被引用过的图片文件名。
 * @param add 登记问题的回调。
 */
async function checkImagePool(dir: string, used: Set<string>, add: AddIssue): Promise<void> {
  const imagesDir = path.join(dir, 'images');
  if (!existsSync(imagesDir)) {
    add('images', 0, '图片目录不存在：images');
    return;
  }
  let entries: string[] = [];
  try {
    entries = await readdir(imagesDir);
  } catch (error) {
    add('images', 0, `图片目录读取失败：${String(error)}`);
    return;
  }
  for (const entry of entries) {
    if (!used.has(entry)) add('images', 0, `图片没有被任何文档引用：images/${entry}`);
  }
}

/**
 * 解析命令行参数。
 *
 * @param argv 去掉运行时和脚本名之后的参数。
 * @returns 目录与要检查的编号。
 */
function parseArgs(argv: string[]): Options {
  let dir = path.join(import.meta.dir, '..');
  const docNos: string[] = [];
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--dir') {
      const value = argv[++i];
      if (!value) throw new Error('--dir 缺少目录参数');
      dir = value;
      continue;
    }
    if (arg.startsWith('--dir=')) {
      dir = arg.slice('--dir='.length);
      continue;
    }
    if (/^\d{1,2}$/.test(arg)) {
      docNos.push(arg.padStart(2, '0'));
      continue;
    }
    throw new Error(`未知参数：${arg}`);
  }
  const known = new Set(DOC_NAMES.map((name) => name.slice(0, 2)));
  for (const docNo of docNos) {
    if (!known.has(docNo)) throw new Error(`没有编号为 ${docNo} 的文档`);
  }
  return { dir: path.resolve(dir), docNos };
}

/**
 * 检查单份文档，返回统计数据和图片引用。
 *
 * @param dir 文档目录。
 * @param name 文件名。
 * @param add 登记问题的回调。
 * @returns 单份文档的统计与图片引用。
 */
async function checkOne(
  dir: string,
  name: string,
  add: AddIssue,
): Promise<{ stats: DocStats; refs: Array<{ name: string; line: number }> }> {
  const docNo = name.slice(0, 2);
  const source = await Bun.file(path.join(dir, name)).text();
  const parsed = parseLines(source);
  for (const start of parsed.unclosed) add(name, start.no, '围栏代码块没有闭合');

  checkHeadings(name, docNo, parsed, add);
  const stats = checkCharts(name, docNo, parsed, add);
  const refs = await checkImages(dir, name, docNo, parsed, add);
  checkBannedWords(name, parsed, add);
  if (docNo !== '00') checkContent(name, parsed, add);
  return { stats, refs };
}

/**
 * 程序入口。
 *
 * @returns 退出码，0 表示全部通过。
 */
async function main(): Promise<number> {
  const options = parseArgs(Bun.argv.slice(2));
  const singleMode = options.docNos.length > 0;
  const targets = singleMode ? DOC_NAMES.filter((name) => options.docNos.includes(name.slice(0, 2))) : [...DOC_NAMES];
  const issues: Issue[] = [];
  const add: AddIssue = (file, line, message) => issues.push({ file, line, message });

  if (!singleMode) await checkDocumentSet(options.dir, add);

  const stats: DocStats = { images: 0, flowcharts: 0, sequences: 0 };
  const coverMap = new Map<string, string[]>();
  const usedImages = new Set<string>();
  let checked = 0;

  for (const name of targets) {
    if (!existsSync(path.join(options.dir, name))) {
      add(name, 0, '文件不存在');
      continue;
    }
    const source = await Bun.file(path.join(options.dir, name)).text();
    const one = await checkOne(options.dir, name, add);
    stats.flowcharts += one.stats.flowcharts;
    stats.sequences += one.stats.sequences;
    stats.images += one.refs.length;
    for (const ref of one.refs) usedImages.add(ref.name);
    coverMap.set(name, extractCovers(source));
    checked++;
  }

  if (!singleMode) {
    await checkCovers(coverMap, add);
    await checkImagePool(options.dir, usedImages, add);
  }

  if (issues.length === 0) {
    console.log(`检查通过：${checked} 份文档，${stats.images} 张图，${stats.flowcharts} 张流程图，${stats.sequences} 张时序图`);
    return 0;
  }

  const order = (file: string): number => {
    const index = DOC_NAMES.indexOf(file);
    return index < 0 ? DOC_NAMES.length : index;
  };
  issues
    .slice()
    .sort((a, b) => order(a.file) - order(b.file) || a.line - b.line || a.message.localeCompare(b.message))
    .forEach((issue) => console.log(`${issue.file}:${issue.line} ${issue.message}`));
  console.log(`检查未通过：${issues.length} 个问题`);
  return 1;
}

if (import.meta.main) {
  try {
    process.exit(await main());
  } catch (error) {
    console.error(`检查器出错：${error instanceof Error ? error.message : String(error)}`);
    process.exit(2);
  }
}
