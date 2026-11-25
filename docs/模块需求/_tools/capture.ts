/**
 * 截图执行器：按配方文件驱动原型，逐步操作后把截图落盘。
 *
 * 每张截图都从重新加载原型开始，执行完立即关闭页面，保证截图之间互不污染。
 * 只依赖 Bun 内置能力与本目录的 cdp.ts，不引入第三方依赖。
 */
import { existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { openPage, type Box, type Page } from './cdp';

/** 配方里的一步操作。 */
export type Step =
  | { t: 'click'; sel: string }
  | { t: 'rclick'; sel: string }
  | { t: 'dblclick'; sel: string }
  | { t: 'hover'; sel: string }
  | { t: 'fill'; sel: string; text: string }
  | { t: 'focus'; sel: string }
  | { t: 'key'; key: string; shift?: boolean }
  | { t: 'scroll'; sel: string; y: number | 'bottom' }
  | { t: 'wait'; ms: number }
  | { t: 'js'; code: string; why: string }
  | { t: 'crop'; sel: string; pad?: number }
  | { t: 'marks'; list: Array<[sel: string, label: string]> };

/** 一张截图的配方：名字、说明和操作步骤。 */
export interface Shot {
  /** 截图短名，只用小写 ASCII 字母、数字和短横线。 */
  name: string;
  /** 写进文档的说明，命令行输出里也会用到。 */
  doc: string;
  /** 是否用了脚本步骤，命令行输出会标注。 */
  viaScript?: boolean;
  /** 按顺序执行的操作。 */
  steps: Step[];
}

/** 配方文件名与图片名前缀允许的模块编号。 */
const MODULE_NO_RE = /^\d{2}$/;
/** 截图短名允许的字符。 */
const SHOT_NAME_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
/** 等待步骤的上限（毫秒）。 */
const MAX_WAIT_MS = 3000;
/** 裁剪时四周留白（页面像素）。 */
const DEFAULT_CROP_PAD = 12;

/** 工具所在目录。 */
const SCRIPT_DIR = import.meta.dir;
/** 配方文件目录。 */
const SHOTS_DIR = join(SCRIPT_DIR, 'shots');
/** 截图默认输出目录。 */
const DEFAULT_OUT_DIR = join(SCRIPT_DIR, '..', 'images');

/** 页面里判断可见性与取位置复用的脚本片段，要求外层已经定义 SEL。 */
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

/** 把未知错误转成可读文本。 */
function reason(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/**
 * 校验并返回一个模块的截图配方。
 *
 * @param moduleNo 模块编号，两位数字，例如 `03`。
 * @param shots 该模块的截图列表。
 * @returns 原样返回的截图列表，便于配方文件直接导出。
 * @throws 模块编号不规范、短名不合规、短名重复、说明为空、脚本步骤缺少原因时抛错。
 */
export function defineShots(moduleNo: string, shots: Shot[]): Shot[] {
  if (!MODULE_NO_RE.test(moduleNo)) {
    throw new Error(`模块编号必须是两位数字：${moduleNo}`);
  }
  const seen = new Set<string>();
  for (const shot of shots) {
    if (!SHOT_NAME_RE.test(shot.name)) {
      throw new Error(`模块 ${moduleNo} 的截图短名只能用 ASCII 小写字母、数字和短横线：${shot.name}`);
    }
    if (seen.has(shot.name)) {
      throw new Error(`模块 ${moduleNo} 的截图短名重复：${shot.name}`);
    }
    seen.add(shot.name);
    if (!shot.doc.trim()) {
      throw new Error(`模块 ${moduleNo} 的截图 ${shot.name} 缺少说明`);
    }
    for (const step of shot.steps) {
      if (step.t === 'js' && !step.why.trim()) {
        throw new Error(`模块 ${moduleNo} 的截图 ${shot.name} 有脚本步骤没有写原因`);
      }
    }
  }
  return shots;
}

/** 生成一段“先找第一个可见元素，再执行 body”的页面脚本，找不到元素时返回 null。 */
function opScript(sel: string, body: string): string {
  return `(() => {
    const SEL = ${JSON.stringify(sel)};
    ${VISIBLE_HELPER}
    const el = firstVisible();
    if (!el) return null;
    ${body}
    return true;
  })()`;
}

/** 执行一段元素操作脚本，找不到可见元素时带动作名抛错。 */
async function runElementScript(page: Page, sel: string, body: string, action: string): Promise<void> {
  const ok = await page.eval<boolean | null>(opScript(sel, body));
  if (!ok) throw new Error(`${action}失败：找不到可见元素 ${sel}`);
}

/** 等一帧再等 60 毫秒，让滚动和重新布局落到画面上。 */
async function settleFrame(page: Page): Promise<void> {
  await page.eval(
    'new Promise((done) => requestAnimationFrame(() => setTimeout(() => done(true), 60)))',
  );
}

/** 给元素填值并触发 input 和 change 事件。 */
async function fillElement(page: Page, sel: string, text: string): Promise<void> {
  const body = `el.focus();
    if ('value' in el) el.value = ${JSON.stringify(text)};
    else el.textContent = ${JSON.stringify(text)};
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));`;
  await runElementScript(page, sel, body, '填值');
}

/** 向当前聚焦元素派发一次 keydown，原型按键处理依赖冒泡到 document。 */
async function pressKey(page: Page, key: string, shift: boolean): Promise<void> {
  const script = `(() => {
    const target = document.activeElement || document.body;
    target.dispatchEvent(new KeyboardEvent('keydown', {
      key: ${JSON.stringify(key)},
      shiftKey: ${shift ? 'true' : 'false'},
      bubbles: true,
      cancelable: true,
    }));
    return true;
  })()`;
  await page.eval(script);
}

/** 滚动元素，`bottom` 表示滚到底。 */
async function scrollElement(page: Page, sel: string, y: number | 'bottom'): Promise<void> {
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
}

/**
 * 计算裁剪范围：所有可见匹配元素的包围盒向外扩 pad，再夹到当前视口内。
 *
 * @returns 页面像素坐标的裁剪框；选择器是 `viewport` 时返回 null，表示整屏。
 * @throws 选择器没有任何可见元素，或匹配项全部在视口外时抛错。
 */
async function cropBox(page: Page, sel: string, pad: number): Promise<Box | null> {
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

/** 叠标记的页面脚本模板，`__SPECS__` 和 `__CLIP__` 在运行时替换成实际数据。 */
const MARKS_PAGE_SCRIPT = `(() => {
  const specs = __SPECS__;
  const clip = __CLIP__;
  const FRAME_PAD = 4;
  const BADGE_SIZE = 28;
  const BADGE_INSET = 2;
  const BADGE_GAP = 2;
  const EDGE = 2;
  const isVisible = (el) => {
    if (!(el instanceof Element) || el.hasAttribute('hidden')) return false;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return false;
    for (let node = el; node; node = node.parentElement) {
      if (getComputedStyle(node).display === 'none') return false;
    }
    return true;
  };
  let maxZ = 1000;
  for (const node of document.querySelectorAll('*')) {
    const z = Number.parseInt(getComputedStyle(node).zIndex, 10);
    if (!Number.isNaN(z) && z > maxZ) maxZ = z;
  }
  const style = document.createElement('style');
  style.setAttribute('data-jj-marks', '1');
  style.textContent =
    '.jj-mark-frame{position:absolute;box-sizing:border-box;border:2px dashed #d93025;'
    + 'pointer-events:none;}'
    + '.jj-mark-badge{position:absolute;width:28px;height:28px;border-radius:50%;'
    + 'background:#1a7f37;color:#fff;border:1px solid #000;box-sizing:border-box;'
    + 'font:700 14px/26px "Microsoft YaHei",sans-serif;text-align:center;'
    + 'pointer-events:none;}';
  document.head.appendChild(style);
  const placed = [];
  const hit = (a, b) =>
    a.x < b.x + BADGE_SIZE && b.x < a.x + BADGE_SIZE && a.y < b.y + BADGE_SIZE && b.y < a.y + BADGE_SIZE;
  // 从起点按行扫描可用位置：与已放圆号相交就向右挪，越过右边界就换到下一行；都放不下返回 null。
  const placeBadge = (startX, startY, left, top, right, bottom) => {
    const minX = Math.max(startX, left + EDGE);
    const maxX = right - EDGE - BADGE_SIZE;
    const maxY = bottom - EDGE - BADGE_SIZE;
    for (let y = Math.max(startY, top + EDGE); y <= maxY; y += BADGE_SIZE + BADGE_GAP) {
      for (let x = minX; x <= maxX; x += BADGE_SIZE + BADGE_GAP) {
        const slot = { x, y };
        if (!placed.some((item) => hit(slot, item))) return slot;
      }
    }
    return null;
  };
  let count = 0;
  for (const spec of specs) {
    const sel = spec[0];
    const label = spec[1];
    let target = null;
    for (const part of sel.split(',').map((item) => item.trim()).filter(Boolean)) {
      for (const node of document.querySelectorAll(part)) {
        if (isVisible(node)) {
          target = node;
          break;
        }
      }
      if (target) break;
    }
    if (!target) return { ok: false, sel };
    const rect = target.getBoundingClientRect();
    const scrollX = window.scrollX;
    const scrollY = window.scrollY;
    const dialog = target.closest('dialog[open]');
    const dialogRect = dialog ? dialog.getBoundingClientRect() : null;
    const framePageX = rect.left + scrollX - FRAME_PAD;
    const framePageY = rect.top + scrollY - FRAME_PAD;
    let limitLeft = scrollX;
    let limitTop = scrollY;
    let limitRight = scrollX + window.innerWidth;
    let limitBottom = scrollY + window.innerHeight;
    if (dialogRect) {
      limitLeft = Math.max(limitLeft, dialogRect.left + scrollX);
      limitTop = Math.max(limitTop, dialogRect.top + scrollY);
      limitRight = Math.min(limitRight, dialogRect.right + scrollX);
      limitBottom = Math.min(limitBottom, dialogRect.bottom + scrollY);
    }
    if (clip) {
      limitLeft = Math.max(limitLeft, clip.x);
      limitTop = Math.max(limitTop, clip.y);
      limitRight = Math.min(limitRight, clip.x + clip.width);
      limitBottom = Math.min(limitBottom, clip.y + clip.height);
    }
    const frameW = rect.width + FRAME_PAD * 2;
    const frameH = rect.height + FRAME_PAD * 2;
    // 方框内左上角优先；方框装不下一个圆号（连内边距都不够）时退回框外上方。
    const fitsInside = frameW >= BADGE_SIZE + BADGE_INSET * 2 && frameH >= BADGE_SIZE + BADGE_INSET * 2;
    const slot =
      (fitsInside ? placeBadge(framePageX + BADGE_INSET, framePageY + BADGE_INSET, limitLeft, limitTop, limitRight, limitBottom) : null)
      ?? placeBadge(framePageX, framePageY - BADGE_SIZE - 6, limitLeft, limitTop, limitRight, limitBottom)
      ?? {
        x: Math.max(limitLeft, Math.min(limitRight - BADGE_SIZE, framePageX)),
        y: Math.max(limitTop, Math.min(limitBottom - BADGE_SIZE, framePageY - BADGE_SIZE - 6)),
      };
    placed.push(slot);
    const badgePageX = slot.x;
    const badgePageY = slot.y;
    const hostOriginX = dialogRect ? dialogRect.left + scrollX : 0;
    const hostOriginY = dialogRect ? dialogRect.top + scrollY : 0;
    const host = dialog || document.body;
    const frame = document.createElement('div');
    frame.className = 'jj-mark-frame';
    frame.style.left = (framePageX - hostOriginX) + 'px';
    frame.style.top = (framePageY - hostOriginY) + 'px';
    frame.style.width = (rect.width + FRAME_PAD * 2) + 'px';
    frame.style.height = (rect.height + FRAME_PAD * 2) + 'px';
    frame.style.zIndex = String(maxZ + 10);
    const badge = document.createElement('div');
    badge.className = 'jj-mark-badge';
    badge.textContent = label;
    badge.style.left = (badgePageX - hostOriginX) + 'px';
    badge.style.top = (badgePageY - hostOriginY) + 'px';
    badge.style.zIndex = String(maxZ + 11);
    host.appendChild(frame);
    host.appendChild(badge);
    count += 1;
  }
  return { ok: true, count };
})()`;

/**
 * 生成叠标记的页面脚本：虚线框加绿色圆号，目标在打开的对话框里时标记放进对话框。
 *
 * 圆号默认压在方框内部左上角，与框左边和上边各留 2 像素；方框太小放不下时
 * 退回方框外上方。同一张截图里位置相同或相近的圆号按标记顺序避让：向右平移，
 * 越过容器右边界后换行，仍然放不下就用回退位夹进容器内。
 */
function marksScript(list: Array<[string, string]>, clip: Box | undefined): string {
  return MARKS_PAGE_SCRIPT.replace('__SPECS__', () => JSON.stringify(list)).replace(
    '__CLIP__',
    () => JSON.stringify(clip ?? null),
  );
}

/** 在页面上叠标记；任一目标找不到可见元素就抛错。 */
async function applyMarks(page: Page, list: Array<[string, string]>, clip: Box | undefined): Promise<void> {
  const result = await page.eval<{ ok: boolean; sel?: string; count?: number }>(marksScript(list, clip));
  if (!result.ok) throw new Error(`标记失败：找不到可见元素 ${result.sel}`);
  await settleFrame(page);
}

/**
 * 执行一步操作。
 *
 * @param clip 当前裁剪范围，标记步骤据此把圆号夹在可见范围内并互相避让。
 * @returns 新的裁剪目标：裁剪框、`viewport`（整屏）或 null（保持原样）。
 */
async function applyStep(page: Page, step: Step, clip: Box | undefined): Promise<Box | 'viewport' | null> {
  switch (step.t) {
    case 'click':
      await runElementScript(
        page,
        step.sel,
        "el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));",
        '点击',
      );
      return null;
    case 'rclick':
      await runElementScript(
        page,
        step.sel,
        "el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, view: window, button: 2, buttons: 2 }));",
        '右键',
      );
      return null;
    case 'dblclick':
      await runElementScript(
        page,
        step.sel,
        "el.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true, view: window, detail: 2 }));",
        '双击',
      );
      return null;
    case 'hover':
      await page.hover(step.sel);
      return null;
    case 'fill':
      await fillElement(page, step.sel, step.text);
      return null;
    case 'focus':
      await runElementScript(page, step.sel, 'el.focus();', '聚焦');
      return null;
    case 'key':
      await pressKey(page, step.key, step.shift === true);
      return null;
    case 'scroll':
      await scrollElement(page, step.sel, step.y);
      return null;
    case 'wait':
      await Bun.sleep(Math.min(Math.max(step.ms, 0), MAX_WAIT_MS));
      return null;
    case 'js':
      await page.eval(`{\n${step.code}\n}`);
      return null;
    case 'crop': {
      const box = await cropBox(page, step.sel, step.pad ?? DEFAULT_CROP_PAD);
      return box ?? 'viewport';
    }
    case 'marks':
      await applyMarks(page, step.list, clip);
      return null;
    default:
      throw new Error(`未知步骤：${JSON.stringify(step)}`);
  }
}

/** 打开页面、重新加载、执行全部步骤并截图；最后无论成败都关闭页面。 */
async function captureShot(shot: Shot, file: string, dpr: number): Promise<void> {
  const page = await openPage({ width: 1440, height: 900, dpr });
  try {
    await page.reload();
    let clip: Box | undefined;
    for (const step of shot.steps) {
      const produced = await applyStep(page, step, clip);
      if (produced === 'viewport') clip = undefined;
      else if (produced) clip = produced;
    }
    await page.shot(file, clip);
  } finally {
    await page.close();
  }
}

/** 一组配方的执行统计。 */
interface Stats {
  ok: number;
  fail: number;
}

/** 命令行参数解析后的结果。 */
interface CliOptions {
  modules: string[];
  only?: string;
  outDir: string;
  dpr: number;
  selftest: boolean;
}

/** 解析命令行参数，出错时抛带用法的错误。 */
function parseArgs(argv: string[]): CliOptions {
  const modules: string[] = [];
  let only: string | undefined;
  let outDir = DEFAULT_OUT_DIR;
  let dpr = 2;
  let selftest = false;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--selftest') {
      selftest = true;
    } else if (arg === '--only' || arg === '--out' || arg === '--dpr') {
      const value = argv[i + 1];
      if (value === undefined) throw new Error(`${arg} 缺少取值`);
      i += 1;
      if (arg === '--only') only = value;
      else if (arg === '--out') outDir = resolve(value);
      else {
        dpr = Number(value);
        if (!Number.isFinite(dpr) || dpr <= 0) throw new Error(`--dpr 必须是正数：${value}`);
      }
    } else if (/^\d{1,2}$/.test(arg)) {
      modules.push(arg.padStart(2, '0'));
    } else {
      throw new Error(`无法识别的参数：${arg}`);
    }
  }
  return { modules: Array.from(new Set(modules)), only, outDir, dpr, selftest };
}

/** 找出 shots 目录里实际存在的模块编号。 */
function discoverModules(): string[] {
  const found: string[] = [];
  for (let no = 0; no <= 10; no++) {
    const moduleNo = String(no).padStart(2, '0');
    if (existsSync(join(SHOTS_DIR, `${moduleNo}.ts`))) found.push(moduleNo);
  }
  return found;
}

/** 跑一个模块的全部配方，逐张输出结果。 */
async function runModule(moduleNo: string, opts: CliOptions): Promise<Stats> {
  const recipe = join(SHOTS_DIR, `${moduleNo}.ts`);
  const stats: Stats = { ok: 0, fail: 0 };
  if (!existsSync(recipe)) {
    console.log(`FAIL ${recipe} 配方文件不存在`);
    stats.fail += 1;
    return stats;
  }
  let shots: Shot[];
  try {
    // 配方路径由命令行编号在运行时决定，静态导入无法覆盖，只能用动态导入。
    const loaded: unknown = (await import(Bun.pathToFileURL(recipe).href)).default;
    if (!Array.isArray(loaded)) throw new Error('配方文件的默认导出不是截图数组');
    shots = loaded as Shot[];
  } catch (err) {
    console.log(`FAIL ${recipe} 配方加载失败：${reason(err)}`);
    stats.fail += 1;
    return stats;
  }
  const selected = opts.only ? shots.filter((shot) => shot.name === opts.only) : shots;
  if (opts.only && selected.length === 0) {
    console.log(`FAIL ${recipe} 模块 ${moduleNo} 没有名为 ${opts.only} 的截图`);
    stats.fail += 1;
    return stats;
  }
  for (const shot of selected) {
    const file = join(opts.outDir, `${moduleNo}-${shot.name}.png`);
    try {
      await captureShot(shot, file, opts.dpr);
      const scripted = shot.viaScript === true || shot.steps.some((step) => step.t === 'js');
      const mark = scripted ? '（含脚本步骤）' : '';
      console.log(`OK ${file} ${shot.doc}${mark}`);
      stats.ok += 1;
    } catch (err) {
      console.log(`FAIL ${file} ${reason(err)}`);
      stats.fail += 1;
    }
  }
  return stats;
}

/** 自检：重新加载原型后截一张整屏图。 */
async function runSelftest(opts: CliOptions): Promise<void> {
  const file = join(opts.outDir, 'selftest.png');
  const page = await openPage({ width: 1440, height: 900, dpr: opts.dpr });
  try {
    await page.reload();
    await page.shot(file);
  } finally {
    await page.close();
  }
  console.log(`OK ${file} 自检整屏`);
}

/** 命令行入口：解析参数，逐个模块执行截图，有失败时退出码为 1。 */
async function main(): Promise<void> {
  let opts: CliOptions;
  try {
    opts = parseArgs(process.argv.slice(2));
  } catch (err) {
    console.log(`FAIL 参数错误：${reason(err)}`);
    console.log('用法：bun capture.ts [NN ...] [--only 名字] [--out 目录] [--dpr 2] [--selftest]');
    process.exitCode = 1;
    return;
  }
  if (opts.selftest) {
    try {
      await runSelftest(opts);
    } catch (err) {
      console.log(`FAIL ${join(opts.outDir, 'selftest.png')} ${reason(err)}`);
      process.exitCode = 1;
    }
    return;
  }
  const modules = opts.modules.length > 0 ? opts.modules : discoverModules();
  const total: Stats = { ok: 0, fail: 0 };
  for (const moduleNo of modules) {
    const stats = await runModule(moduleNo, opts);
    total.ok += stats.ok;
    total.fail += stats.fail;
  }
  console.log(`汇总：共 ${total.ok + total.fail} 张，成功 ${total.ok} 张，失败 ${total.fail} 张。`);
  if (total.fail > 0) process.exitCode = 1;
}

if (import.meta.main) {
  await main();
}
