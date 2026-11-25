/**
 * Rust 命令调用的唯一出口。
 *
 * 约定：其他前端文件一律不得直接调用 `invoke(`，新增命令先在这里登记类型化函数，
 * 参数与返回值都按 Rust 侧的命令签名声明。
 */
import { invoke } from '@tauri-apps/api/core';

/**
 * 设置通道探针：确认 `ping_settings` 命令已注册。
 *
 * @returns Rust 侧固定字符串 `pong:settings`。
 */
export function pingSettings(): Promise<string> {
  return invoke<string>('ping_settings');
}

/**
 * 提醒通道探针。
 *
 * @returns Rust 侧固定字符串 `pong:reminder`。
 */
export function pingReminder(): Promise<string> {
  return invoke<string>('ping_reminder');
}

/**
 * 内容库通道探针。
 *
 * @returns Rust 侧固定字符串 `pong:library`。
 */
export function pingLibrary(): Promise<string> {
  return invoke<string>('ping_library');
}

/**
 * 任务通道探针，计划看板与今日清单共用。
 *
 * @returns Rust 侧固定字符串 `pong:task`。
 */
export function pingTask(): Promise<string> {
  return invoke<string>('ping_task');
}

/**
 * 调度器通道探针。
 *
 * @returns Rust 侧固定字符串 `pong:scheduler`。
 */
export function pingScheduler(): Promise<string> {
  return invoke<string>('ping_scheduler');
}
