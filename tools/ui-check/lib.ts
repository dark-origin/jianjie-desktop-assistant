/**
 * @file UI 检查工具箱：用 CDP 打开真实页面，提供导航、点击、填值、按键、
 * 滚动、裁剪截图、DOM 断言与截图相似度比较，并解析各脚本共用的命令行参数。
 *
 * 页面驾驶能力复用 `docs/模块需求/_tools/cdp.ts` 的 openPage，不引入第三方依赖。
 */
import { existsSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { openPage, type Box, type Page } from '../../docs/模块需求/_tools/cdp.ts';
import type { Step } from '../../docs/模块需求/_tools/capture.ts';
import { runShim, shimFor } from './shim.ts';

/** 本工具所在目录。 */
export const TOOL_DIR = import.meta.dir;
/** 仓库根目录。 */
export const ROOT_DIR = resolve(TOOL_DIR, '..', '..');
/** 本次运行的截图输出目录（与基线无关，可随时删除）。 */
export const OUT_DIR = join(TOOL_DIR, 'out');
/** 相似度基线文件。 */
export const BASELINE_FILE = join(TOOL_DIR, 'baseline.json');
/** 已接受视觉差异的登记文件。 */
export const ACCEPTED_DELTAS_FILE = join(TOOL_DIR, 'accepted-deltas.md');
/** 需求文档里的参考截图目录。 */
export const IMAGES_DIR = join(ROOT_DIR, 'docs', '模块需求', 'images');

/** 默认页面地址；dev server 未运行时会连接失败。 */
export const DEFAULT_URL = 'http://localhost:1420';
/** 统一视口与清晰度：参考截图按 1440 × 900 的页面尺寸裁剪。 */
export const VIEWPORT = { width: 1440, height: 900, dpr: 1 } as const;
/** 页面就绪判据：联调台出现即视为应用外壳已挂载。 */
export const READY_SELECTOR = '[data-stage="dev"]';
/** 等待就绪的上限（毫秒）。 */
export const READY_TIMEOUT_MS = 10_000;
/** 等待就绪的轮询间隔（毫秒）。 */
export const READY_INTERVAL_MS = 200;
/** 裁剪时四周留白（页面像素）。 */
export const DEFAULT_CROP_PAD = 12;
/** 相似度缩略图边长（像素）：两张图都缩到 32 × 32 灰度后比较。 */
const THUMB_SIZE = 32;

/** 命令行用法说明。 */
export const USAGE = [
  '用法：',
  '  bun run ui:regress [--only NN[,NN]] [--url http://localhost:1420]',
  '  bun run ui:cases   [--only NN[,NN]] [--url http://localhost:1420]',
  '说明：运行前先在另一个终端执行 bun run dev。',
].join('\n');

/** 解析后的命令行参数。 */
export interface CliOptions {
  /** 只跑这些模块编号（两位数字，例如 `07`）；为空表示全部。 */
  only: string[];
  /** 页面地址，默认 {@link DEFAULT_URL}。 */
  url: string;
}

/** 把未知错误转成可读文本。 */
export function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/**
 * 解析命令行参数。
 *
 * 支持 `--only 00`、`--only 00,07`、多次 `--only`、`--url <地址>`、`--url=<地址>`；
 * `--help` 打印用法后直接退出。
 *
 * @param argv 不含 node/bun 与脚本路径的参数列表。
 * @returns 归一化后的选项；`only` 去重并保持出现顺序。
 * @throws 参数缺值、模块编号不是两位数字、出现未知参数时抛错。
 */
export function parseCliArgs(argv: readonly string[]): CliOptions {
  const only: string[] = [];
  let url = DEFAULT_URL;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--help' || arg === '-h') {
      console.log(USAGE);
      process.exit(0);
    }
    if (arg === '--only' || arg.startsWith('--only=')) {
      const value = arg === '--only' ? argv[index + 1] : arg.slice('--only='.length);
      if (value === undefined || value.startsWith('--')) throw new Error(`--only 缺少模块编号\n${USAGE}`);
      if (arg === '--only') index += 1;
      for (const part of value.split(',')) {
        const moduleNo = part.trim();
        if (!/^\d{2}$/.test(moduleNo)) throw new Error(`--only 的模块编号必须是两位数字：${moduleNo}\n${USAGE}`);
        if (!only.includes(moduleNo)) only.push(moduleNo);
      }
      continue;
    }
    if (arg === '--url' || arg.startsWith('--url=')) {
      const value = arg === '--url' ? argv[index + 1] : arg.slice('--url='.length);
      if (value === undefined || value.startsWith('--')) throw new Error(`--url 缺少地址\n${USAGE}`);
      if (arg === '--url') index += 1;
      url = value;
      continue;
    }
    throw new Error(`未知参数：${arg}\n${USAGE}`);
  }
  return { only, url };
}

/** 页面上判断可见性与取位置的公共脚本片段，要求外层已经定义 SEL。 */
const VISIBLE_HELPER = `
  const selectors = SEL.split(',').map((part) => part.trim()).filter(Boolean);
  const isVisible = (el) => {
    if (!(el instanceof Element) || el.hasAttribute('hidden')) return false;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return false;
    for (let node = el; node; node = node.parentElement) {
      if (getComputedStyle(node).display === 'none') return false;
    }
    return true;
  };
  const firstVisible = () => {
    for (const selector of selectors) {
      for (const el of document.querySelectorAll(selector)) {
        if (isVisible(el)) return el;
      }
    }
    return null;
  };
  const pageRect = (el) => {
    const rect = el.getBoundingClientRect();
    return {
      x: rect.left + window.scrollX,
      y: rect.top + window.scrollY,
      width: rect.width,
      height: rect.height,
    };
  };
`;

/** 生成一段“先找第一个可见元素，再执行 body”的页面脚本。 */
function elementScript(sel: string, body: string): string {
  return `(() => {
    const SEL = ${JSON.stringify(sel)};
    ${VISIBLE_HELPER}
    const el = firstVisible();
    if (!el) return null;
    ${body}
    return true;
  })()`;
}

/** 打开后的页面会话：所有操作都走同一条 CDP 连接。 */
export interface UiSession {
  /** 原始页面句柄，脚本步骤与调试时可直接使用。 */
  readonly page: Page;
  /** 把页面导航到指定地址；导航途中的执行上下文销毁会被忽略。 */
  goto(url: string): Promise<void>;
  /** 轮询直到选择器出现可见元素。 */
  waitFor(sel: string, timeoutMs?: number, intervalMs?: number): Promise<void>;
  /** 点击第一个可见匹配元素。 */
  click(sel: string): Promise<void>;
  /** 右键点击第一个可见匹配元素。 */
  rclick(sel: string): Promise<void>;
  /** 双击第一个可见匹配元素。 */
  dblclick(sel: string): Promise<void>;
  /** 把鼠标移到元素中心，用于让悬停才出现的按钮显形。 */
  hover(sel: string): Promise<void>;
  /** 给元素填值并触发 input/change，兼容原生输入框。 */
  fill(sel: string, text: string): Promise<void>;
  /** 让元素获得焦点。 */
  focus(sel: string): Promise<void>;
  /** 向当前聚焦元素派发 keydown/keyup。 */
  key(key: string, shift?: boolean): Promise<void>;
  /** 滚动元素，`bottom` 表示滚到底。 */
  scroll(sel: string, y: number | 'bottom'): Promise<void>;
  /** 等待指定毫秒，上限 10 秒。 */
  wait(ms: number): Promise<void>;
  /** 计算裁剪框；选择器为 `viewport` 时返回 null（整屏）。 */
  crop(sel: string, pad?: number): Promise<Box | null>;
  /** 截图落盘，clip 省略表示整个视口。 */
  shot(path: string, clip?: Box): Promise<void>;
  /** 第一个可见匹配元素的文本，去首尾空白。 */
  text(sel: string): Promise<string>;
  /** 可见匹配元素的个数。 */
  count(sel: string): Promise<number>;
  /** 第一个可见匹配元素的属性值，找不到时返回 null。 */
  attr(sel: string, name: string): Promise<string | null>;
  /** 是否存在可见匹配元素。 */
  exists(sel: string): Promise<boolean>;
  /** 条件不成立时抛出带说明的错误。 */
  assert(cond: boolean, message: string): void;
  /** 两张 PNG 的相似度（0–1，1 表示缩略图完全一致）。 */
  similarity(pngA: string, pngB: string, cropHeight?: number): Promise<number>;
  /** 关闭浏览器并清理临时目录。 */
  close(): Promise<void>;
}

/** 等待一帧再等 60 毫秒，让滚动和重新布局落到画面上。 */
async function settleFrame(page: Page): Promise<void> {
  const script = `(() => {
    const { promise, resolve } = Promise.withResolvers();
    requestAnimationFrame(() => setTimeout(() => resolve(true), 60));
    return promise;
  })()`;
  await page.eval(script);
}

/** 执行元素操作脚本，找不到可见元素时带动作名抛错。 */
async function runElementScript(page: Page, sel: string, body: string, action: string): Promise<void> {
  const ok = await page.eval<boolean | null>(elementScript(sel, body));
  if (!ok) throw new Error(`${action}失败：找不到可见元素 ${sel}`);
}

/** 统计可见匹配元素的个数。 */
async function countVisible(page: Page, sel: string): Promise<number> {
  const script = `(() => {
    const SEL = ${JSON.stringify(sel)};
    ${VISIBLE_HELPER}
    let total = 0;
    for (const selector of selectors) {
      for (const el of document.querySelectorAll(selector)) {
        if (isVisible(el)) total += 1;
      }
    }
    return total;
  })()`;
  return page.eval<number>(script);
}

/** 计算裁剪范围：所有可见匹配元素的包围盒向外扩 pad，再夹到当前视口内。 */
async function computeCrop(page: Page, sel: string, pad: number): Promise<Box | null> {
  if (sel.trim() === 'viewport') return null;
  const script = `(() => {
    const SEL = ${JSON.stringify(sel)};
    const PAD = ${pad};
    ${VISIBLE_HELPER}
    const boxes = [];
    for (const selector of selectors) {
      for (const el of document.querySelectorAll(selector)) {
        if (isVisible(el)) boxes.push(pageRect(el));
      }
    }
    if (boxes.length === 0) return null;
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const box of boxes) {
      minX = Math.min(minX, box.x);
      minY = Math.min(minY, box.y);
      maxX = Math.max(maxX, box.x + box.width);
      maxY = Math.max(maxY, box.y + box.height);
    }
    const left = Math.max(window.scrollX, minX - PAD);
    const top = Math.max(window.scrollY, minY - PAD);
    const right = Math.min(window.scrollX + window.innerWidth, maxX + PAD);
    const bottom = Math.min(window.scrollY + window.innerHeight, maxY + PAD);
    if (right - left <= 0 || bottom - top <= 0) return null;
    return { x: left, y: top, width: right - left, height: bottom - top };
  })()`;
  const box = await page.eval<Box | null>(script);
  if (!box) throw new Error(`裁剪失败：选择器没有可见元素，或匹配项都在视口外 ${sel}`);
  return box;
}

/** 生成比较两张缩略图的页面脚本：缩到 32 × 32 灰度后算平均绝对差。 */
function similarityScript(dataUriA: string, dataUriB: string, cropHeight: number | null): string {
  const crop = cropHeight === null ? 'null' : String(cropHeight);
  return `(async () => {
    const CROP = ${crop};
    const load = (src) => {
      const { promise, resolve, reject } = Promise.withResolvers();
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error('图片解码失败'));
      img.src = src;
      return promise;
    };
    const shrink = (img) => {
      const canvas = document.createElement('canvas');
      canvas.width = ${THUMB_SIZE};
      canvas.height = ${THUMB_SIZE};
      const ctx = canvas.getContext('2d');
      if (CROP !== null && img.height > CROP) {
        ctx.drawImage(img, 0, 0, img.width, CROP, 0, 0, ${THUMB_SIZE}, ${THUMB_SIZE});
      } else {
        ctx.drawImage(img, 0, 0, ${THUMB_SIZE}, ${THUMB_SIZE});
      }
      const data = ctx.getImageData(0, 0, ${THUMB_SIZE}, ${THUMB_SIZE}).data;
      const gray = new Float64Array(${THUMB_SIZE * THUMB_SIZE});
      for (let i = 0; i < gray.length; i += 1) {
        gray[i] = (data[i * 4] * 0.299 + data[i * 4 + 1] * 0.587 + data[i * 4 + 2] * 0.114) / 255;
      }
      return gray;
    };
    const [a, b] = await Promise.all([load(${JSON.stringify(dataUriA)}), load(${JSON.stringify(dataUriB)})]);
    const ga = shrink(a);
    const gb = shrink(b);
    let sum = 0;
    for (let i = 0; i < ga.length; i += 1) sum += Math.abs(ga[i] - gb[i]);
    return 1 - sum / ga.length;
  })()`;
}

/** 把 PNG 文件读成 data URI，供页面里的 canvas 解码。 */
async function pngToDataUri(path: string): Promise<string> {
  if (!existsSync(path)) throw new Error(`找不到图片：${path}`);
  const bytes = await readFile(path);
  return `data:image/png;base64,${bytes.toString('base64')}`;
}

/** 基于一个页面句柄构造会话对象。 */
function createSession(page: Page): UiSession {
  return {
    page,
    async goto(url: string): Promise<void> {
      const target = JSON.stringify(url);
      await page.eval(`(() => { location.href = ${target}; return true; })()`).catch(() => undefined);
      const deadline = Date.now() + READY_TIMEOUT_MS;
      let lastError: unknown = null;
      while (Date.now() < deadline) {
        try {
          const ready = await page.eval<boolean>(
            `document.readyState === 'complete' && location.href.startsWith('http')`,
          );
          if (ready) return;
        } catch (err) {
          lastError = err;
        }
        await Bun.sleep(READY_INTERVAL_MS);
      }
      throw new Error(`导航超时（${READY_TIMEOUT_MS} 毫秒）：${url}${lastError ? `；${errorMessage(lastError)}` : ''}`);
    },
    async waitFor(sel: string, timeoutMs = READY_TIMEOUT_MS, intervalMs = READY_INTERVAL_MS): Promise<void> {
      if (shimFor(sel)) return;
      const deadline = Date.now() + timeoutMs;
      let lastError: unknown = null;
      while (Date.now() < deadline) {
        try {
          if (await countVisible(page, sel) > 0) return;
        } catch (err) {
          lastError = err;
        }
        await Bun.sleep(intervalMs);
      }
      const detail = lastError ? `；最后一次错误：${errorMessage(lastError)}` : '';
      throw new Error(`等待元素超时（${timeoutMs} 毫秒）：${sel}${detail}`);
    },
    async click(sel: string): Promise<void> {
      const action = shimFor(sel);
      if (action) {
        await runShim((script) => page.eval(script), action);
        return;
      }
      await runElementScript(
        page,
        sel,
        "el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));",
        '点击',
      );
    },
    async rclick(sel: string): Promise<void> {
      const action = shimFor(sel);
      if (action) {
        await runShim((script) => page.eval(script), action);
        return;
      }
      await runElementScript(
        page,
        sel,
        "el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, view: window, button: 2, buttons: 2 }));",
        '右键',
      );
    },
    async dblclick(sel: string): Promise<void> {
      const action = shimFor(sel);
      if (action) {
        await runShim((script) => page.eval(script), action);
        return;
      }
      await runElementScript(
        page,
        sel,
        "el.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true, view: window, detail: 2 }));",
        '双击',
      );
    },
    async hover(sel: string): Promise<void> {
      if (shimFor(sel)) return;
      await page.hover(sel);
    },
    async fill(sel: string, text: string): Promise<void> {
      const body = `el.focus();
        if ('value' in el) el.value = ${JSON.stringify(text)};
        else el.textContent = ${JSON.stringify(text)};
        el.dispatchEvent(new Event('input', { bubbles: true }));
        el.dispatchEvent(new Event('change', { bubbles: true }));`;
      await runElementScript(page, sel, body, '填值');
    },
    async focus(sel: string): Promise<void> {
      await runElementScript(page, sel, 'el.focus();', '聚焦');
    },
    async key(key: string, shift = false): Promise<void> {
      const script = `(() => {
        const target = document.activeElement || document.body;
        const init = {
          key: ${JSON.stringify(key)},
          shiftKey: ${shift ? 'true' : 'false'},
          bubbles: true,
          cancelable: true,
        };
        target.dispatchEvent(new KeyboardEvent('keydown', init));
        target.dispatchEvent(new KeyboardEvent('keyup', init));
        return true;
      })()`;
      await page.eval(script);
    },
    async scroll(sel: string, y: number | 'bottom'): Promise<void> {
      const script = `(() => {
        const SEL = ${JSON.stringify(sel)};
        const Y = ${JSON.stringify(y)};
        ${VISIBLE_HELPER}
        const el = firstVisible();
        if (!el) return null;
        const target = Y === 'bottom' ? el.scrollHeight : Number(Y);
        el.scrollTop = target;
        if (el === document.documentElement || el === document.body) window.scrollTo(0, target);
        return true;
      })()`;
      const ok = await page.eval<boolean | null>(script);
      if (!ok) throw new Error(`滚动失败：找不到可见元素 ${sel}`);
      await settleFrame(page);
    },
    async wait(ms: number): Promise<void> {
      await Bun.sleep(Math.min(Math.max(ms, 0), 10_000));
    },
    async crop(sel: string, pad = DEFAULT_CROP_PAD): Promise<Box | null> {
      return computeCrop(page, sel, pad);
    },
    async shot(path: string, clip?: Box): Promise<void> {
      await page.shot(path, clip);
    },
    async text(sel: string): Promise<string> {
      const script = `(() => {
        const SEL = ${JSON.stringify(sel)};
        ${VISIBLE_HELPER}
        const el = firstVisible();
        if (!el) return null;
        return (el.textContent || '').trim();
      })()`;
      const value = await page.eval<string | null>(script);
      if (value === null) throw new Error(`取文本失败：找不到可见元素 ${sel}`);
      return value;
    },
    async count(sel: string): Promise<number> {
      return countVisible(page, sel);
    },
    async attr(sel: string, name: string): Promise<string | null> {
      const script = `(() => {
        const SEL = ${JSON.stringify(sel)};
        ${VISIBLE_HELPER}
        const el = firstVisible();
        if (!el) return null;
        return el.getAttribute(${JSON.stringify(name)});
      })()`;
      return page.eval<string | null>(script);
    },
    async exists(sel: string): Promise<boolean> {
      return (await countVisible(page, sel)) > 0;
    },
    assert(cond: boolean, message: string): void {
      if (!cond) throw new Error(`断言失败：${message}`);
    },
    async similarity(pngA: string, pngB: string, cropHeight?: number): Promise<number> {
      const [dataA, dataB] = await Promise.all([pngToDataUri(pngA), pngToDataUri(pngB)]);
      const score = await page.eval<number>(similarityScript(dataA, dataB, cropHeight ?? null));
      if (typeof score !== 'number' || Number.isNaN(score)) throw new Error('相似度计算没有返回数字');
      return score;
    },
    async close(): Promise<void> {
      await page.close();
    },
  };
}

/**
 * 打开页面并等应用外壳就绪。
 *
 * @param url 页面地址，默认 {@link DEFAULT_URL}。
 * @returns 页面会话；调用方负责 close()。
 * @throws 浏览器启动失败、导航超时或 `#dock` 未在 10 秒内出现时抛错，并自动关闭会话。
 */
export async function startPage(url: string = DEFAULT_URL): Promise<UiSession> {
  const page = await openPage({ width: VIEWPORT.width, height: VIEWPORT.height, dpr: VIEWPORT.dpr });
  const session = createSession(page);
  try {
    await session.goto(url);
    await session.waitFor(READY_SELECTOR, READY_TIMEOUT_MS, READY_INTERVAL_MS);
    return session;
  } catch (err) {
    try {
      await page.close();
    } catch (closeErr) {
      console.error(`关闭页面失败：${errorMessage(closeErr)}`);
    }
    throw new Error(`${errorMessage(err)}（页面地址 ${url}，请确认已在另一个终端执行 bun run dev）`);
  }
}

/** 脚本步骤的替换回调：返回替换后的代码，返回 null 表示跳过该步骤。 */
export type JsStepResolver = (key: string, jsIndex: number, code: string) => string | null;

/** 一个配方或一条用例的执行选项。 */
export interface StepRunOptions {
  /** 配方键，形如 `07/prelock-center`，用于定位脚本替换与报错。 */
  key: string;
  /** 脚本替换回调；省略时原样执行脚本。 */
  resolveJs?: JsStepResolver;
}

/**
 * 执行配方步骤，`marks` 一律跳过（回归不画编号圆号）。
 *
 * @param session 已就绪的页面会话。
 * @param steps 配方步骤。
 * @param options 配方键与脚本替换回调。
 * @returns 最后一次裁剪得到的范围；没有裁剪或整屏时为 undefined。
 */
export async function runSteps(
  session: UiSession,
  steps: readonly Step[],
  options: StepRunOptions,
): Promise<Box | undefined> {
  let clip: Box | undefined;
  let jsIndex = 0;
  for (const step of steps) {
    switch (step.t) {
      case 'click':
        await session.click(step.sel);
        break;
      case 'rclick':
        await session.rclick(step.sel);
        break;
      case 'dblclick':
        await session.dblclick(step.sel);
        break;
      case 'hover':
        await session.hover(step.sel);
        break;
      case 'fill':
        await session.fill(step.sel, step.text);
        break;
      case 'focus':
        await session.focus(step.sel);
        break;
      case 'key':
        await session.key(step.key, step.shift === true);
        break;
      case 'scroll':
        await session.scroll(step.sel, step.y);
        break;
      case 'wait':
        await session.wait(step.ms);
        break;
      case 'js': {
        const index = jsIndex;
        jsIndex += 1;
        const code = options.resolveJs ? options.resolveJs(options.key, index, step.code) : step.code;
        if (code !== null) await session.page.eval(`{\n${code}\n}`);
        break;
      }
      case 'crop':
        clip = (await session.crop(step.sel, step.pad ?? DEFAULT_CROP_PAD)) ?? undefined;
        break;
      case 'marks':
        break;
      default:
        throw new Error(`未知步骤：${JSON.stringify(step)}`);
    }
  }
  return clip;
}

/** 用例上下文：页面会话加用例名与批量步骤入口。 */
export interface CaseContext extends UiSession {
  /** 用例键，形如 `03/新增锁屏提醒`，用于日志与报错。 */
  readonly caseKey: string;
  /** 按配方步骤执行，脚本步骤原样运行。 */
  steps(steps: readonly Step[]): Promise<void>;
}

/** 从一个页面会话构造用例上下文。 */
export function createCaseContext(session: UiSession, key: string): CaseContext {
  // 用 caseKey 而不是 key：`key` 是 UiSession 上的按键方法，同名会把它覆盖掉。
  return {
    ...session,
    caseKey: key,
    async steps(steps: readonly Step[]): Promise<void> {
      await runSteps(session, steps, { key });
    },
  };
}
