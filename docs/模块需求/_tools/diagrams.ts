/**
 * 图表校验：用 mermaid 官方库把文档里的每张图真正解析、渲染一遍，同时导出 PNG 供评审人查看。
 *
 * 用法：bun docs/模块需求/_tools/diagrams.ts --mermaid <mermaid.min.js 路径> [--out 目录] [--file 单个 md] [NN ...]
 * 只依赖 Bun 与浏览器助手，不引入其他依赖。
 */
import { existsSync, statSync } from 'node:fs';
import { readdir } from 'node:fs/promises';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { openPage, type Box, type Page } from './cdp.ts';

/** 渲染结果的默认输出目录。 */
const DEFAULT_OUT = 'C:/Users/n0tf0/.omp/tmp/jj-docs-diagrams';
/** 扫描文档的默认目录：本工具所在目录的上一级。 */
const DEFAULT_DIR = dirname(import.meta.dir);
/** 渲染视口与清晰度，PNG 是 CSS 像素的两倍。 */
const VIEWPORT = { width: 1440, height: 900, dpr: 2 };
/** 图片四周留白（CSS 像素）。 */
const PAD = 16;
/** 输出文件名的兜底前缀，用于文件名不是 NN- 开头的 Markdown。 */
const FALLBACK_PREFIX = 'doc';

/** 命令行参数解析结果。 */
interface Options {
  /** mermaid 整包脚本的路径，必填。 */
  mermaid: string;
  /** 图片输出目录。 */
  out: string;
  /** 文档所在目录。 */
  dir: string;
  /** 只校验单个 Markdown 文件；为空表示按目录扫描。 */
  file: string;
  /** 需要校验的模块编号，例如 01；为空表示全部。 */
  modules: string[];
}

/** 从文档里提取出的一个 mermaid 代码块。 */
interface DiagramBlock {
  /** 所属 Markdown 文件的绝对路径。 */
  file: string;
  /** 本文件内的序号，从 1 开始。 */
  index: number;
  /** 图题，取自代码块前一行的 `**图 NN-k：标题**`；没有时是「无图题」。 */
  title: string;
  /** 图类型：flowchart、sequenceDiagram 或其他。 */
  type: string;
  /** 代码块正文，已去掉首尾空白。 */
  code: string;
}

/** 单张图的校验结果。 */
interface CheckResult {
  /** 被校验的代码块。 */
  block: DiagramBlock;
  /** 解析、渲染、截图是否全部成功。 */
  ok: boolean;
  /** 失败原因；通过时为空字符串。 */
  reason: string;
  /** 导出的图片路径；失败时可能为空字符串。 */
  image: string;
}

/** 页面渲染脚本的返回结构。 */
interface RenderReply {
  ok: boolean;
  /** 失败阶段：解析、渲染或挂载。 */
  stage?: 'parse' | 'render' | 'mount';
  /** 失败原文。 */
  error?: string;
  /** 渲染容器左上角的页面坐标。 */
  x?: number;
  y?: number;
  /** 渲染容器的宽高（CSS 像素）。 */
  width?: number;
  height?: number;
}

/** 把未知错误转成可读文本。 */
function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** 读取命令行参数并校验必填项，出错时抛异常说明原因。 */
function parseArgs(argv: string[]): Options {
  const opts: Options = {
    mermaid: '',
    out: DEFAULT_OUT,
    dir: DEFAULT_DIR,
    file: '',
    modules: [],
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--mermaid') opts.mermaid = requireValue(argv, ++i, arg);
    else if (arg === '--out') opts.out = requireValue(argv, ++i, arg);
    else if (arg === '--dir') opts.dir = requireValue(argv, ++i, arg);
    else if (arg === '--file') opts.file = requireValue(argv, ++i, arg);
    else if (/^\d{2}$/.test(arg)) opts.modules.push(arg);
    else throw new Error(`无法识别的参数：${arg}`);
  }
  if (!opts.mermaid) throw new Error('缺少必填参数 --mermaid <mermaid.min.js 路径>');
  if (!existsSync(opts.mermaid)) throw new Error(`mermaid 脚本不存在：${opts.mermaid}`);
  return opts;
}

/** 取某个带值参数的下一个值，缺值时抛异常并指明参数名。 */
function requireValue(argv: string[], index: number, flag: string): string {
  const value = argv[index];
  if (!value || value.startsWith('--')) throw new Error(`参数 ${flag} 缺少取值`);
  return value;
}

/** 列出要校验的文档：单文件、选中的模块编号，或目录下全部 Markdown。 */
async function listDocuments(opts: Options): Promise<string[]> {
  if (opts.file) {
    const file = resolve(opts.file);
    if (!existsSync(file)) throw new Error(`文档不存在：${file}`);
    return [file];
  }
  const entries = await readdir(opts.dir, { withFileTypes: true });
  const docs = entries
    .filter((entry) => entry.isFile() && entry.name.endsWith('.md'))
    .map((entry) => resolve(opts.dir, entry.name))
    .sort();
  if (opts.modules.length === 0) return docs;
  const picked = docs.filter((doc) => opts.modules.includes(basename(doc).slice(0, 2)));
  if (picked.length === 0) {
    throw new Error(`目录 ${opts.dir} 里没有编号为 ${opts.modules.join('、')} 的文档`);
  }
  return picked;
}

/** 从一份文档里按顺序提取全部 mermaid 代码块，并记录图题与图类型。 */
async function extractBlocks(file: string): Promise<DiagramBlock[]> {
  const text = (await Bun.file(file).text()).replace(/\r\n?/g, '\n');
  const lines = text.split('\n');
  const blocks: DiagramBlock[] = [];
  let fenceLine = -1;
  let buffer: string[] | null = null;
  for (let i = 0; i < lines.length; i++) {
    const trimmed = lines[i].trim();
    if (buffer === null && /^```mermaid\b/i.test(trimmed)) {
      buffer = [];
      fenceLine = i;
      continue;
    }
    if (buffer !== null && /^```\s*$/.test(trimmed)) {
      const code = buffer.join('\n').trim();
      if (code) {
        blocks.push({
          file,
          index: blocks.length + 1,
          title: findTitle(lines, fenceLine),
          type: classifyType(code),
          code,
        });
      }
      buffer = null;
      continue;
    }
    if (buffer !== null) buffer.push(lines[i]);
  }
  return blocks;
}

/** 从代码块上方找图题：跳过空行，取第一行 `**图 NN-k：标题**` 的内文，没有时返回「无图题」。 */
function findTitle(lines: string[], fenceLine: number): string {
  for (let i = fenceLine - 1; i >= 0; i--) {
    const trimmed = lines[i].trim();
    if (!trimmed) continue;
    const match = /^\*\*\s*(图[^*]*?)\s*\*\*$/.exec(trimmed);
    return match ? match[1].trim() : '无图题';
  }
  return '无图题';
}

/** 按首行关键字判断图类型。 */
function classifyType(code: string): string {
  const first = code.split('\n').map((line) => line.trim()).find(Boolean) ?? '';
  if (/^(flowchart|graph)\b/.test(first)) return 'flowchart';
  if (/^sequenceDiagram\b/.test(first)) return 'sequenceDiagram';
  return '其他';
}

/** 生成页面初始化脚本：加渲染容器、初始化 mermaid、等字体就绪。 */
function buildSetupScript(): string {
  return `(async () => {
  document.documentElement.style.margin = '0';
  document.body.style.cssText = 'margin:0;padding:0;background:#ffffff;';
  const host = document.createElement('div');
  host.id = 'jj-host';
  host.style.cssText = 'position:absolute;left:${PAD}px;top:${PAD}px;';
  document.body.appendChild(host);
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: 'loose',
    theme: 'default',
    fontFamily: 'Microsoft YaHei, sans-serif',
  });
  await document.fonts.ready;
  return true;
})()`;
}

/**
 * 生成单张图的渲染脚本：先解析，再渲染，再挂进容器并量出尺寸。
 * 返回结构区分解析、渲染、挂载三个阶段，便于报告具体原因。
 */
function buildRenderScript(code: string, id: string): string {
  return `(async () => {
  const code = ${JSON.stringify(code)};
  try {
    await mermaid.parse(code);
  } catch (e) {
    return { ok: false, stage: 'parse', error: String((e && (e.message || e.str)) || e) };
  }
  let svg = '';
  try {
    const out = await mermaid.render(${JSON.stringify(id)}, code);
    svg = out.svg;
  } catch (e) {
    return { ok: false, stage: 'render', error: String((e && (e.message || e.str)) || e) };
  }
  const host = document.getElementById('jj-host');
  if (!host) return { ok: false, stage: 'mount', error: '页面里没有渲染容器' };
  host.innerHTML = svg;
  const el = host.querySelector('svg');
  if (!el) return { ok: false, stage: 'mount', error: '渲染结果里没有 svg' };
  const vb = el.viewBox && el.viewBox.baseVal;
  if (!vb || vb.width <= 0 || vb.height <= 0) {
    return { ok: false, stage: 'mount', error: 'svg 的 viewBox 尺寸为 0' };
  }
  el.setAttribute('width', String(vb.width));
  el.setAttribute('height', String(vb.height));
  el.style.maxWidth = 'none';
  const rect = host.getBoundingClientRect();
  return { ok: true, x: rect.x, y: rect.y, width: rect.width, height: rect.height };
})()`;
}

/** 把失败阶段翻成中文说明。 */
function stageLabel(stage: RenderReply['stage']): string {
  if (stage === 'parse') return '解析错误';
  if (stage === 'render') return '渲染错误';
  if (stage === 'mount') return '挂载错误';
  return '未知错误';
}

/** 把多行错误压成一行并截断；解析错误优先带出 Expecting 那一行，保留最关键的线索。 */
function shorten(text: string, max = 120): string {
  const lines = text
    .replace(/\r/g, '')
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean);
  const head = lines[0] ?? '未知错误';
  const expectation = lines.find((line) => /^Expecting\b/.test(line));
  const source = expectation && lines.length > 1 ? `${head} ${expectation}` : lines.join(' ');
  const flat = source.replace(/\s+/g, ' ');
  return flat.length > max ? `${flat.slice(0, max)}…` : flat;
}

/** 计算字符串的显示宽度：中日韩全角字符按两格算，让表格列对齐。 */
function visualWidth(text: string): number {
  let width = 0;
  for (const ch of text) {
    width += /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe4f\uff00-\uff60\uffe0-\uffe6]/.test(ch)
      ? 2
      : 1;
  }
  return width;
}

/** 输出校验结果表：文件、图题、类型、结果。 */
function printTable(results: CheckResult[]): void {
  const header = ['文件', '图题', '类型', '结果'];
  const rows = results.map((result) => [
    basename(result.block.file),
    result.block.title,
    result.block.type,
    result.ok ? '通过' : `失败：${result.reason}`,
  ]);
  const widths = header.map((_, col) =>
    Math.max(visualWidth(header[col]), ...rows.map((row) => visualWidth(row[col]))),
  );
  const render = (cells: string[]): string =>
    cells
      .map((cell, col) => cell + ' '.repeat(Math.max(0, widths[col] - visualWidth(cell))))
      .join(' | ');
  console.log(render(header));
  console.log(widths.map((width) => '-'.repeat(width)).join('-|-'));
  for (const row of rows) console.log(render(row));
}

/** 由文档文件名得图片前缀：NN- 开头的取编号，否则用清洗后的文件名。 */
function modulePrefix(file: string): string {
  const name = basename(file).replace(/\.md$/i, '');
  const matched = /^(\d{2})[-_]/.exec(name);
  if (matched) return matched[1];
  const cleaned = name.replace(/[^A-Za-z0-9_-]+/g, '_').replace(/^_+|_+$/g, '');
  return cleaned || FALLBACK_PREFIX;
}

/** 渲染一张图并截图落盘；任何一步失败都记录原因，不中断后续图片。 */
async function renderBlock(page: Page, block: DiagramBlock, seq: number, image: string): Promise<CheckResult> {
  let reply: RenderReply;
  try {
    reply = await page.eval<RenderReply>(buildRenderScript(block.code, `jjd${seq}`));
  } catch (err) {
    return { block, ok: false, image: '', reason: `页面执行失败：${shorten(errorMessage(err))}` };
  }
  if (!reply.ok) {
    return { block, ok: false, image: '', reason: `${stageLabel(reply.stage)}：${shorten(reply.error ?? '')}` };
  }
  const width = reply.width ?? 0;
  const height = reply.height ?? 0;
  if (width <= 0 || height <= 0) {
    return { block, ok: false, image: '', reason: '量出来的图宽高为 0，不导出空图' };
  }
  const box: Box = {
    x: Math.max(0, (reply.x ?? PAD) - PAD),
    y: Math.max(0, (reply.y ?? PAD) - PAD),
    width: width + PAD * 2,
    height: height + PAD * 2,
  };
  try {
    await page.shot(image, box);
  } catch (err) {
    return { block, ok: false, image, reason: `截图失败：${shorten(errorMessage(err))}` };
  }
  if (!existsSync(image) || statSync(image).size === 0) {
    return { block, ok: false, image, reason: '截图文件为空' };
  }
  return { block, ok: true, image, reason: '' };
}

/** 逐份读文档、逐张渲染，返回全部结果。 */
async function runChecks(page: Page, files: string[], outDir: string): Promise<CheckResult[]> {
  const results: CheckResult[] = [];
  let seq = 0;
  for (const file of files) {
    const blocks = await extractBlocks(file);
    const prefix = modulePrefix(file);
    for (const block of blocks) {
      seq += 1;
      const image = join(outDir, `${prefix}-diagram-${block.index}.png`);
      results.push(await renderBlock(page, block, seq, image));
    }
  }
  return results;
}

/** 命令行入口：解析参数、启动浏览器、逐张校验、打印表格并给出退出码。 */
async function main(): Promise<void> {
  let opts: Options;
  try {
    opts = parseArgs(process.argv.slice(2));
  } catch (err) {
    console.error(`参数错误：${errorMessage(err)}`);
    process.exitCode = 1;
    return;
  }
  let files: string[];
  try {
    files = await listDocuments(opts);
  } catch (err) {
    console.error(`读取文档失败：${errorMessage(err)}`);
    process.exitCode = 1;
    return;
  }

  const page = await openPage(VIEWPORT);
  let results: CheckResult[] = [];
  try {
    await page.eval(await Bun.file(opts.mermaid).text());
    await page.eval(buildSetupScript());
    results = await runChecks(page, files, opts.out);
  } catch (err) {
    console.error(`校验中止：${errorMessage(err)}`);
    process.exitCode = 1;
  } finally {
    await page.close();
  }

  if (results.length === 0) {
    console.log('本次没有找到 mermaid 代码块');
  } else {
    printTable(results);
    const failed = results.filter((result) => !result.ok);
    console.log(
      `共 ${results.length} 张图：通过 ${results.length - failed.length}，失败 ${failed.length}；图片目录 ${resolve(opts.out)}`,
    );
    if (failed.length > 0) process.exitCode = 1;
  }
  if (files.length === 0) console.log(`目录 ${relative(process.cwd(), opts.dir) || '.'} 下没有 Markdown 文档`);
}

if (import.meta.main) await main();
