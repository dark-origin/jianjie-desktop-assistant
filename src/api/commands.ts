/**
 * 前端调用 Rust 命令的唯一出口。
 *
 * 约定：`invoke(` 只允许出现在本文件。界面与 store 一律经 `callCommand()` 发命令；
 * 命令 id 经 `toRustCommandName()` 换成 Rust 注册名后直接 `invoke()`。
 */
import { invoke } from '@tauri-apps/api/core';

import { COMMAND_TIMEOUT_MS, toRustCommandName } from './contract';

/** 命令失败对象的形状，与 Rust 的 `CommandError` 一致。 */
interface CommandFailure {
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
function toFailure(name: string, err: unknown): CommandFailure {
  if (typeof err === 'object' && err !== null && 'code' in err && 'message' in err) {
    const detail = err as { code: unknown; message: unknown; stale?: unknown };
    const failure: CommandFailure = {
      ok: false,
      code: String(detail.code),
      message: String(detail.message),
      stale: detail.stale,
    };
    console.error('[ipc] Rust 命令失败', { command: name, code: failure.code, message: failure.message });
    return failure;
  }
  const message = err instanceof Error ? err.message : String(err);
  const failure: CommandFailure = { ok: false, code: 'transport', message: message || `命令失败：${name}` };
  console.error('[ipc] Tauri 传输失败', { command: name, error: err, message: failure.message });
  return failure;
}

/**
 * 把命令 id 映射成 Rust 注册名后调用 `invoke`，被拒绝时转成失败对象。
 *
 * @param name 命令 id，取值见 `src/api/contract.ts`。
 * @param args 命令入参，省略表示无参。
 * @returns 命令的原始返回值，由调用方按命令签名收窄。
 */
async function send(name: string, args?: Record<string, unknown>): Promise<unknown> {
  try {
    return await invoke(toRustCommandName(name), args);
  } catch (err) {
    return toFailure(name, err);
  }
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
    return (await send(name, args)) as T;
  }

  let timer: number | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      const error = new Error(`命令超时：${name}`);
      console.error('[ipc] 命令超时', { command: name, timeoutMs, error });
      reject(error);
    }, timeoutMs);
  });

  try {
    const result = await Promise.race([send(name, args), timeout]);
    return result as T;
  } finally {
    clearTimeout(timer);
  }
}
