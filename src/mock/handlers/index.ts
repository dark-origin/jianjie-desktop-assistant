/**
 * Mock 命令处理器汇总。
 *
 * 用 `import.meta.glob` 收集同目录下各模块的 handler 文件（每个文件默认导出一张
 * 「命令 id → 处理函数」表），合并成一张总表后对外只暴露 `handle()`。
 * 模块新增命令只需改 `src/api/contract.ts` 与自己的 handler 文件，本文件不随模块增减而修改。
 *
 * 命令执行统一走 `withSync()`：改完共享域后带版本号提交，多个窗口同时改同一份数据
 * 时以先提交者为准，后提交者用最新快照重放一次。
 */

import { ALL_COMMANDS } from '../../api/contract';
import { createCtx, type Ctx } from '../context';
import { withSync } from '../sync';

/** 单个命令处理函数：入参是命令参数与上下文，返回值是模块视图或失败对象。 */
export type Handler = (args: Record<string, unknown>, ctx: Ctx) => unknown | Promise<unknown>;

/** handler 模块的默认导出形状。 */
interface HandlerModule {
  /** 该模块的命令表。 */
  default: Record<string, Handler>;
}

/**
 * 收集目录下除本文件外的全部 handler 模块。
 *
 * 排除 `./index.ts` 自身，否则 eager glob 会把本文件拉进来形成自引用。
 */
const HANDLER_MODULES = import.meta.glob<HandlerModule>(['./*.ts', '!./index.ts'], { eager: true });

/** 合并后的命令表，模块加载时构建一次。 */
const HANDLERS = new Map<string, Handler>();

/** 命令 id 全集，用于识别 handler 表里的多余键。 */
const KNOWN_COMMANDS: ReadonlySet<string> = new Set(ALL_COMMANDS);

for (const [path, module] of Object.entries(HANDLER_MODULES)) {
  const table = module.default;
  if (!table || typeof table !== 'object') {
    console.error(`handler 模块缺少默认导出：${path}`);
    continue;
  }

  for (const [name, handler] of Object.entries(table)) {
    if (typeof handler !== 'function') {
      console.error(`handler 不是函数：${path} 的 ${name}`);
      continue;
    }
    if (!KNOWN_COMMANDS.has(name)) {
      console.error(`handler 表里有未登记的命令：${name}（来自 ${path}，请先补 src/api/contract.ts）`);
      continue;
    }
    if (HANDLERS.has(name)) {
      console.error(`命令被重复实现：${name}（来自 ${path}），后注册的覆盖先注册的`);
    }
    HANDLERS.set(name, handler);
  }
}

/**
 * 执行一条 Mock 命令。
 *
 * 未实现的命令返回失败对象并告警；处理函数抛错时同样转成失败对象，调用方看到统一的
 * `{ ok: false, message }`，不会因异常中断界面。
 *
 * @param name 命令 id，取值见 `src/api/contract.ts` 的 `COMMAND_GROUPS`
 * @param args 命令入参，省略表示无参
 * @returns 处理函数返回值，或 `{ ok: false, message }`
 */
export async function handle(
  name: string,
  args: Record<string, unknown> = {},
): Promise<unknown> {
  const handler = HANDLERS.get(name);
  if (!handler) {
    console.warn(`未实现的命令：${name}`);
    return { ok: false, code: 'unimplemented', message: `命令未实现：${name}` };
  }

  return withSync(async () => {
    try {
      return await handler(args, createCtx());
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      console.error(`命令执行失败：${name}`, error);
      return { ok: false, code: 'handler', message };
    }
  });
}
