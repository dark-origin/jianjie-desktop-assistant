/**
 * 前端调用 Rust 命令的唯一出口。
 *
 * 约定：`invoke(` 只允许出现在本文件。界面、store 与 Mock 一律经
 * `callCommand()` 发命令；`NATIVE_COMMAND_SET` 里的命令打到 Rust，其余打到 Mock。
 * 浏览器环境下原生命令由 `src/mock/native.ts` 的替身接管，界面代码无需区分环境。
 */
import { invoke } from '@tauri-apps/api/core';

import { COMMAND_TIMEOUT_MS, NATIVE_COMMAND_SET } from './contract';

/**
 * 命令传输实现：把命令名与入参交给某一侧（Tauri 或 Mock）并取回返回值。
 *
 * @param name 命令 id，取值见 `src/api/contract.ts`。
 * @param args 命令入参，省略表示无参。
 * @returns 命令的原始返回值，由调用方按命令签名收窄。
 */
export type CommandTransport = (name: string, args?: Record<string, unknown>) => Promise<unknown>;

/** 命令失败对象的形状，与 Rust 的 `CommandError` 一致。 */
export interface CommandFailure {
  ok: false;
  code: string;
  message: string;
  stale?: unknown;
}

/**
 * 把被拒绝的调用转成失败对象，供调用方按 `ok === false` 统一处理。
 *
 * @param name 命令 id，用于兜底文案。
 * @param err 传输层抛出的错误。
 * @returns 失败对象。
 */
export function toFailure(name: string, err: unknown): CommandFailure {
  if (typeof err === 'object' && err !== null && 'code' in err && 'message' in err) {
    const detail = err as { code: unknown; message: unknown; stale?: unknown };
    return {
      ok: false,
      code: String(detail.code),
      message: String(detail.message),
      stale: detail.stale,
    };
  }
  const message = err instanceof Error ? err.message : String(err);
  return { ok: false, code: 'transport', message: message || `命令失败：${name}` };
}

/** 默认传输：直接调用 Tauri 的 `invoke`，被拒绝时转成失败对象。 */
const defaultTransport: CommandTransport = async (name, args) => {
  try {
    return await invoke(name, args);
  } catch (err) {
    return toFailure(name, err);
  }
};

/** 当前生效的传输实现，默认指向 Tauri。 */
let transport: CommandTransport = defaultTransport;

/**
 * 替换命令传输实现，Mock 模式用它换成内存调用。
 *
 * @param fn 新的传输实现。
 */
export function setCommandTransport(fn: CommandTransport): void {
  transport = fn;
}

/** 恢复默认传输，供测试与热更新清理使用。 */
export function resetCommandTransport(): void {
  transport = defaultTransport;
}

/**
 * 绕过路由直接调用 Tauri，只给 Mock 装配层分流使用。
 *
 * @param name 原生命令 id。
 * @param args 命令入参。
 * @returns 命令返回值。
 */
export function invokeNative(name: string, args?: Record<string, unknown>): Promise<unknown> {
  return defaultTransport(name, args);
}

/**
 * 判断一条命令是否走原生通道。
 *
 * @param name 命令 id。
 * @returns 属于原生命令表时为 `true`。
 */
export function isNative(name: string): boolean {
  return NATIVE_COMMAND_SET.has(name);
}

/**
 * 调用一个命令，超过 `timeoutMs` 未返回即抛错。
 *
 * @param name 命令 id。
 * @param args 命令入参，省略表示无参。
 * @param timeoutMs 超时毫秒数，省略取 `COMMAND_TIMEOUT_MS`；`0`（或负数）表示不限时，
 * 用于系统文件对话框这类可能长时间停留的命令。
 * @returns 命令返回值，按 `T` 收窄。
 * @throws {Error} 超时（错误信息为 `命令超时：<name>`）。
 */
export async function callCommand<T>(
  name: string,
  args?: Record<string, unknown>,
  timeoutMs: number = COMMAND_TIMEOUT_MS,
): Promise<T> {
  if (timeoutMs <= 0) {
    return (await transport(name, args)) as T;
  }

  let timer: number | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`命令超时：${name}`)), timeoutMs);
  });

  try {
    const result = await Promise.race([transport(name, args), timeout]);
    return result as T;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * 不设超时地把命令打到原生侧，失败只写控制台。
 *
 * 给 `src/mock/` 里不需要返回值、也不该被超时打断的地方用（例如推提示条）。
 *
 * @param name 命令 id。
 * @param args 命令入参，省略表示无参。
 */
export function sendNative(name: string, args?: Record<string, unknown>): void {
  void transport(name, args).catch((err: unknown) => {
    console.warn(`原生命令发送失败：${name}`, err);
  });
}
