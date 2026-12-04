#!/usr/bin/env bun
/**
 * @file 截图回归：按 `docs/模块需求/_tools/shots/` 的 107 张配方驱动真实页面，
 * 截图后与 `docs/模块需求/images/` 的同名参考图比较相似度，并对照基线给出
 * PASS / WARN / FAIL。有 FAIL 时退出码为 1。
 *
 * 运行前提：另一个终端已执行 `bun run dev`（默认监听 1420）。
 */
import { existsSync } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import shotSet00 from '../../docs/模块需求/_tools/shots/00.ts';
import shotSet01 from '../../docs/模块需求/_tools/shots/01.ts';
import shotSet02 from '../../docs/模块需求/_tools/shots/02.ts';
import shotSet03 from '../../docs/模块需求/_tools/shots/03.ts';
import shotSet04 from '../../docs/模块需求/_tools/shots/04.ts';
import shotSet05 from '../../docs/模块需求/_tools/shots/05.ts';
import shotSet06 from '../../docs/模块需求/_tools/shots/06.ts';
import shotSet07 from '../../docs/模块需求/_tools/shots/07.ts';
import shotSet08 from '../../docs/模块需求/_tools/shots/08.ts';
import shotSet09 from '../../docs/模块需求/_tools/shots/09.ts';
import shotSet10 from '../../docs/模块需求/_tools/shots/10.ts';
import type { Shot } from '../../docs/模块需求/_tools/capture.ts';
import {
  ACCEPTED_DELTAS_FILE,
  BASELINE_FILE,
  IMAGES_DIR,
  OUT_DIR,
  errorMessage,
  parseCliArgs,
  runSteps,
  startPage,
  type CliOptions,
  type UiSession,
} from './lib.ts';
import { resolveJsStep } from './overrides.ts';

/** 模块编号与配方集合，数组顺序即执行顺序（对象键会把 `10` 排到前面）。 */
const SHOT_SETS: readonly { moduleNo: string; shots: readonly Shot[] }[] = [
  { moduleNo: '00', shots: shotSet00 },
  { moduleNo: '01', shots: shotSet01 },
  { moduleNo: '02', shots: shotSet02 },
  { moduleNo: '03', shots: shotSet03 },
  { moduleNo: '04', shots: shotSet04 },
  { moduleNo: '05', shots: shotSet05 },
  { moduleNo: '06', shots: shotSet06 },
  { moduleNo: '07', shots: shotSet07 },
  { moduleNo: '08', shots: shotSet08 },
  { moduleNo: '09', shots: shotSet09 },
  { moduleNo: '10', shots: shotSet10 },
];

/** 应用默认打开的设置页签是「常规」，配方按原型默认停在「提醒管理」，先切过去。 */
const PREPARE_STEP_SELECTOR = '[data-tab="reminders"]';
/** 如果配方第一步就是切窗口，跳过默认页签前置（设置中心此时不可见）。 */
const WINDOW_STEP_SELECTORS: Record<string, true> = {
  '#dock-board': true,
  '#dock-tasks': true,
  '#dock-settings': true,
};
/** 通用前置切完页签后的等待（毫秒），让列表完成渲染。 */
const PREPARE_WAIT_MS = 150;
/** 截图前额外等待（毫秒），等动画与计时落到稳定画面。 */
const SHOT_SETTLE_MS = 300;
/** 绝对相似度下限。 */
const SIMILARITY_FLOOR = 0.85;
/** 相对基线的允许跌幅。 */
const BASELINE_TOLERANCE = 0.03;
/** 整屏参考图的高度：底部 56 像素是已移除的任务栏，比较时只取顶部这段。 */
const VIEWPORT_CROP_HEIGHT = 844;
/**
 * 已作废的配方：内容就是自绘任务栏或页面内托盘菜单，功能已改由系统托盘与
 * 独立窗口承担，改由 `tools/ui-check/windows.ts` 的真机用例覆盖。
 */
const RETIRED: Record<string, true> = {
  '00/shell': true,
  '06/paused-dock': true,
  '01/shell': true,
  '01/dock-preview-menu': true,
  '01/tray-menu': true,
  '01/minimized': true,
  '01/quit-confirm': true,
  '01/quit-card': true,
  '01/restarted': true,
  '01/tray-normal': true,
  '01/tray-paused': true,
  '01/tray-reminding': true,
  '01/window-buttons': true,
};

/** 单张截图的判定结果。 */
type Status = 'PASS' | 'WARN' | 'FAIL' | 'SKIP';

/** 单张截图的执行结果。 */
interface ShotResult {
  /** 配方键，形如 `00/shell`。 */
  key: string;
  /** 判定结果。 */
  status: Status;
  /** 相似度；执行失败或没有参考图时为 null。 */
  score: number | null;
  /** 基线分数；首次记录或新增时为 null。 */
  baseline: number | null;
  /** 说明文字：失败原因、差异登记或新增基线。 */
  detail: string;
}

/** 基线文件的结构。 */
type Baseline = Record<string, number>;

/** 读取基线；文件不存在返回 null，内容非法时抛错（避免把坏文件当首次记录）。 */
async function readBaseline(): Promise<Baseline | null> {
  if (!existsSync(BASELINE_FILE)) return null;
  const text = await readFile(BASELINE_FILE, 'utf8');
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch (err) {
    throw new Error(`${BASELINE_FILE} 不是合法 JSON：${errorMessage(err)}`);
  }
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error(`${BASELINE_FILE} 必须是一个「配方键 → 分数」的对象`);
  }
  const baseline: Baseline = {};
  for (const [key, value] of Object.entries(parsed)) {
    if (typeof value !== 'number' || Number.isNaN(value)) {
      throw new Error(`${BASELINE_FILE} 里 ${key} 的分数不是数字`);
    }
    baseline[key] = value;
  }
  return baseline;
}

/** 从差异登记文件里取出所有 `NN/短名` 键。 */
function parseAcceptedDeltas(text: string): Set<string> {
  const keys = new Set<string>();
  for (const match of text.matchAll(/\d{2}\/[a-z0-9]+(?:-[a-z0-9]+)*/g)) keys.add(match[0]);
  return keys;
}

/** 读取差异登记；文件不存在视为没有登记。 */
async function readAcceptedDeltas(): Promise<Set<string>> {
  if (!existsSync(ACCEPTED_DELTAS_FILE)) return new Set<string>();
  return parseAcceptedDeltas(await readFile(ACCEPTED_DELTAS_FILE, 'utf8'));
}

/** 判定一张截图的最终状态。 */
function judge(key: string, score: number, baseline: number | null, accepted: Set<string>): Status {
  const dropped = baseline !== null && score < baseline - BASELINE_TOLERANCE;
  const belowFloor = score < SIMILARITY_FLOOR;
  if (!dropped && !belowFloor) return 'PASS';
  return accepted.has(key) ? 'WARN' : 'FAIL';
}

/** 执行一张配方并比较相似度；任何异常都转成 FAIL 结果。 */
async function runShot(
  moduleNo: string,
  shot: Shot,
  url: string,
  baseline: Baseline | null,
  accepted: Set<string>,
): Promise<ShotResult> {
  const key = `${moduleNo}/${shot.name}`;
  if (RETIRED[key]) {
    return { key, status: 'SKIP', score: null, baseline: null, detail: '已作废：内容改为真机验证' };
  }
  const outPath = join(OUT_DIR, `${moduleNo}-${shot.name}.png`);
  const refPath = join(IMAGES_DIR, `${moduleNo}-${shot.name}.png`);
  const base = baseline && key in baseline ? baseline[key] : null;
  let session: UiSession | null = null;
  const started = Date.now();
  try {
    session = await startPage(url);
    const first = shot.steps[0];
    const switchesWindow = first !== undefined && first.t === 'click' && WINDOW_STEP_SELECTORS[first.sel] === true;
    if (!switchesWindow) {
      await session.click(PREPARE_STEP_SELECTOR);
      await session.wait(PREPARE_WAIT_MS);
    }
    const clip = await runSteps(session, shot.steps, { key, resolveJs: resolveJsStep });
    await session.wait(SHOT_SETTLE_MS);
    await session.shot(outPath, clip);
    if (!existsSync(refPath)) {
      return { key, status: 'FAIL', score: null, baseline: base, detail: `缺少参考图 ${refPath}` };
    }
    const score = clip
      ? await session.similarity(outPath, refPath)
      : await session.similarity(outPath, refPath, VIEWPORT_CROP_HEIGHT);
    const detail = `${((Date.now() - started) / 1000).toFixed(1)}s`;
    return { key, status: judge(key, score, base, accepted), score, baseline: base, detail };
  } catch (err) {
    return {
      key,
      status: 'FAIL',
      score: null,
      baseline: base,
      detail: errorMessage(err),
    };
  } finally {
    if (session) {
      try {
        await session.close();
      } catch (err) {
        console.log(`WARN ${key} 关闭页面失败：${errorMessage(err)}`);
      }
    }
  }
}

/** 打印单张结果。 */
function printResult(result: ShotResult, recording: boolean): void {
  if (result.score === null) {
    console.log(`${result.status} ${result.key}  ${result.detail}`);
    return;
  }
  const score = result.score.toFixed(3);
  const base = result.baseline === null ? '—' : result.baseline.toFixed(3);
  const note = result.detail ? `  ${result.detail}` : '';
  const extra = recording ? '' : `  基线 ${base}`;
  console.log(`${result.status} ${result.key}  ${score}${extra}${note}`);
}

/** 解析要跑的模块编号。 */
function selectedModules(options: CliOptions): string[] {
  const known = SHOT_SETS.map((item) => item.moduleNo);
  if (options.only.length === 0) return known;
  const unknown = options.only.filter((moduleNo) => !known.includes(moduleNo));
  if (unknown.length > 0) {
    throw new Error(`没有这些模块的配方：${unknown.join('、')}；可用：${known.join('、')}`);
  }
  return options.only;
}

/** 程序入口。 */
async function main(): Promise<void> {
  let options: CliOptions;
  try {
    options = parseCliArgs(Bun.argv.slice(2));
  } catch (err) {
    console.log(`FAIL 参数错误：${errorMessage(err)}`);
    process.exitCode = 1;
    return;
  }
  let baseline: Baseline | null;
  let accepted: Set<string>;
  try {
    baseline = await readBaseline();
    accepted = await readAcceptedDeltas();
  } catch (err) {
    console.log(`FAIL ${errorMessage(err)}`);
    process.exitCode = 1;
    return;
  }
  const recording = baseline === null;
  await mkdir(OUT_DIR, { recursive: true });

  let modules: string[];
  try {
    modules = selectedModules(options);
  } catch (err) {
    console.log(`FAIL ${errorMessage(err)}`);
    process.exitCode = 1;
    return;
  }

  const results: ShotResult[] = [];
  for (const { moduleNo, shots } of SHOT_SETS.filter((item) => modules.includes(item.moduleNo))) {
    console.log(`== ${moduleNo}（${shots.length} 张）`);
    for (const shot of shots) {
      const result = await runShot(moduleNo, shot, options.url, baseline, accepted);
      results.push(result);
      printResult(result, recording);
    }
  }

  const counts: Record<Status, number> = { PASS: 0, WARN: 0, FAIL: 0, SKIP: 0 };
  for (const result of results) counts[result.status] += 1;
  console.log(
    `汇总：共 ${results.length} 张，PASS ${counts.PASS} 张，WARN ${counts.WARN} 张，FAIL ${counts.FAIL} 张，SKIP ${counts.SKIP} 张。`,
  );

  const next: Baseline = { ...(baseline ?? {}) };
  let recorded = 0;
  for (const result of results) {
    if (result.score === null || result.key in next) continue;
    next[result.key] = Number(result.score.toFixed(4));
    recorded += 1;
  }
  if (baseline !== null || recorded > 0) {
    try {
      await writeFile(BASELINE_FILE, `${JSON.stringify(next, null, 2)}\n`, 'utf8');
    } catch (err) {
      console.log(`FAIL 写入基线失败：${errorMessage(err)}`);
      process.exitCode = 1;
    }
  }
  if (recording) {
    const scored = results.filter((item) => item.score !== null).length;
    console.log(
      scored > 0 ? `已记录 ${scored} 张基线 → ${BASELINE_FILE}` : '本次没有可比对的截图，未写入基线',
    );
  } else if (recorded > 0) {
    console.log(`已补充 ${recorded} 张新基线 → ${BASELINE_FILE}`);
  }
  if (counts.FAIL > 0) process.exitCode = 1;
}

await main();
