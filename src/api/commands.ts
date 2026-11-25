/**
 * 前端调用 Rust 命令的唯一出口。
 *
 * 约定：`invoke(` 只允许出现在本文件。界面、store 与 Mock 一律经
 * `callCommand()` 发命令；Mock 阶段由 `installMock()` 注入内存传输实现，
 * 接入 Rust 后无需改动任何调用方。
 */
import { invoke } from '@tauri-apps/api/core';

import { COMMAND_TIMEOUT_MS } from './contract';

/**
 * 命令传输实现：把命令名与入参交给某一侧（Tauri 或 Mock）并取回返回值。
 *
 * @param name 命令 id，取值见 `src/api/contract.ts` 的 `COMMAND_GROUPS`。
 * @param args 命令入参，省略表示无参。
 * @returns 命令的原始返回值，由调用方按命令签名收窄类型。
 */
export type CommandTransport = (name: string, args?: Record<string, unknown>) => Promise<unknown>;

/** 默认传输：直接调用 Tauri 的 `invoke`。 */
const defaultTransport: CommandTransport = (name, args) => invoke(name, args);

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
 * 调用一个命令，超过 `COMMAND_TIMEOUT_MS` 未返回即抛错。
 *
 * @param name 命令 id。
 * @param args 命令入参，省略表示无参。
 * @returns 命令返回值，按 `T` 收窄。
 * @throws {Error} 传输实现拒绝，或超时（错误信息为 `命令超时：<name>`）。
 */
export async function callCommand<T>(
  name: string,
  args?: Record<string, unknown>,
): Promise<T> {
  let timer: number | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`命令超时：${name}`)), COMMAND_TIMEOUT_MS);
  });

  try {
    const result = await Promise.race([transport(name, args), timeout]);
    return result as T;
  } finally {
    clearTimeout(timer);
  }
}
