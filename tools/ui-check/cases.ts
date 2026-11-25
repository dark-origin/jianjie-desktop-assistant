#!/usr/bin/env bun
/**
 * @file 界面用例：从 `tools/ui-check/cases/` 收集用例并串行执行，输出 PASS/FAIL 计数。
 *
 * 每个用例文件可以导出单个用例、用例数组，或 `{ cases: [...] }`；单个用例写成
 * `{ name, run(ctx) }`（自己操作页面）或 `{ name, steps }`（按配方步骤执行）。
 * 用例目录不存在或为空时视为 0 条用例，退出码为 0。
 *
 * 运行前提：另一个终端已执行 `bun run dev`（默认监听 1420）。
 */
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Step } from '../../docs/模块需求/_tools/capture.ts';
import {
  TOOL_DIR,
  createCaseContext,
  errorMessage,
  parseCliArgs,
  startPage,
  type CaseContext,
  type CliOptions,
  type UiSession,
} from './lib.ts';

/** 用例文件目录。 */
const CASES_DIR = join(TOOL_DIR, 'cases');
/** 用例文件名允许的形式：两位模块编号，或如 `flows` 的链路文件。 */
const CASE_FILE_RE = /^[a-z0-9][a-z0-9-]*\.ts$/;

/** 单个用例的定义。 */
interface CaseDefinition {
  /** 用例名，输出里会带上所在文件的模块前缀。 */
  name: string;
  /** 自己操作页面的用例体。 */
  run?: (ctx: CaseContext) => Promise<void> | void;
  /** 按配方步骤执行的用例体。 */
  steps?: readonly Step[];
}

/** 来自某个文件的用例。 */
interface LoadedCase {
  /** 日志里的键，形如 `03/新增锁屏提醒` 或 `flows/04 试播 → 锁屏`。 */
  key: string;
  /** 原始用例定义。 */
  definition: CaseDefinition;
}

/** 单个用例的执行结果。 */
interface CaseResult {
  /** 日志里的键。 */
  key: string;
  /** 是否通过。 */
  ok: boolean;
  /** 失败原因或耗时说明。 */
  detail: string;
}

/**
 * 把一个用例定义收窄成 {@link CaseDefinition}。
 *
 * @param value 导出的原始值。
 * @param file 所在文件名，用于报错。
 * @param index 在数组里的下标，用于报错。
 * @throws 缺少名称、既没有 run 也没有 steps、字段类型不对时抛错。
 */
function toCaseDefinition(value: unknown, file: string, index: number): CaseDefinition {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error(`${file} 的第 ${index + 1} 条用例不是对象`);
  }
  const candidate = value as Record<string, unknown>;
  const name = candidate.name;
  if (typeof name !== 'string' || name.trim() === '') {
    throw new Error(`${file} 的第 ${index + 1} 条用例缺少 name`);
  }
  const run = candidate.run;
  if (run !== undefined && typeof run !== 'function') {
    throw new Error(`${file} 的用例「${name}」的 run 不是函数`);
  }
  const steps = candidate.steps;
  if (steps !== undefined && !Array.isArray(steps)) {
    throw new Error(`${file} 的用例「${name}」的 steps 不是数组`);
  }
  if (run === undefined && steps === undefined) {
    throw new Error(`${file} 的用例「${name}」既没有 run 也没有 steps`);
  }
  return {
    name,
    run: run as CaseDefinition['run'],
    steps: steps as CaseDefinition['steps'],
  };
}

/** 把一个文件的导出整理成用例列表。 */
function toCaseList(exported: unknown, file: string): CaseDefinition[] {
  if (Array.isArray(exported)) {
    return exported.map((item, index) => toCaseDefinition(item, file, index));
  }
  if (typeof exported === 'object' && exported !== null) {
    const cases = (exported as Record<string, unknown>).cases;
    if (Array.isArray(cases)) return cases.map((item, index) => toCaseDefinition(item, file, index));
  }
  return [toCaseDefinition(exported, file, 0)];
}

/** 列出用例文件；`--only` 只保留文件名前缀命中的模块。 */
function listCaseFiles(options: CliOptions): string[] {
  if (!existsSync(CASES_DIR)) return [];
  const files = [...new Bun.Glob('*.ts').scanSync({ cwd: CASES_DIR, onlyFiles: true })]
    .filter((file) => CASE_FILE_RE.test(file))
    .sort();
  if (options.only.length === 0) return files;
  return files.filter((file) => options.only.includes(file.slice(0, 2)));
}

/** 载入一个文件的用例；导出既可以是 default，也可以是命名导出 cases。 */
async function loadFile(file: string): Promise<LoadedCase[]> {
  // 用例文件按目录在运行时发现，作者时无法静态列出，只能用动态导入。
  const module: unknown = await import(pathToFileURL(join(CASES_DIR, file)).href);
  if (typeof module !== 'object' || module === null) throw new Error(`${file} 没有可用的导出`);
  const record = module as Record<string, unknown>;
  const exported = record.default ?? record.cases;
  if (exported === undefined) throw new Error(`${file} 没有 default 或 cases 导出`);
  const prefix = file.replace(/\.ts$/, '');
  return toCaseList(exported, file).map((definition) => ({
    key: `${prefix}/${definition.name}`,
    definition,
  }));
}

/** 执行一条用例。 */
async function runCase(loaded: LoadedCase, url: string): Promise<CaseResult> {
  let session: UiSession | null = null;
  const started = Date.now();
  try {
    session = await startPage(url);
    const ctx = createCaseContext(session, loaded.key);
    const { run, steps } = loaded.definition;
    if (run) await run(ctx);
    else if (steps) await ctx.steps(steps);
    return { key: loaded.key, ok: true, detail: `${((Date.now() - started) / 1000).toFixed(1)}s` };
  } catch (err) {
    return { key: loaded.key, ok: false, detail: errorMessage(err) };
  } finally {
    if (session) {
      try {
        await session.close();
      } catch (err) {
        console.log(`WARN ${loaded.key} 关闭页面失败：${errorMessage(err)}`);
      }
    }
  }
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

  const files = listCaseFiles(options);
  if (files.length === 0) {
    console.log(`未找到用例文件（${CASES_DIR}），共 0 条用例。`);
    return;
  }

  const results: CaseResult[] = [];
  for (const file of files) {
    let loaded: LoadedCase[];
    try {
      loaded = await loadFile(file);
    } catch (err) {
      results.push({ key: file, ok: false, detail: errorMessage(err) });
      console.log(`FAIL ${file}  ${errorMessage(err)}`);
      continue;
    }
    for (const item of loaded) {
      const result = await runCase(item, options.url);
      results.push(result);
      console.log(`${result.ok ? 'PASS' : 'FAIL'} ${result.key}  ${result.detail}`);
    }
  }

  const passed = results.filter((result) => result.ok).length;
  const failed = results.length - passed;
  console.log(`汇总：共 ${results.length} 条，PASS ${passed} 条，FAIL ${failed} 条。`);
  if (failed > 0) process.exitCode = 1;
}

await main();
