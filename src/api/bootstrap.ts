/**
 * 六个共享域的启动对齐。
 *
 * 存档由 Rust 在启动时恢复：没有存档时后端用 `domain::seed` 的默认数据播种并落盘，
 * 因此前端只负责拉一次快照，不再递交基准数据（原 `data_init` 播种链路已删除）。
 *
 * 浏览器 Mock 用自己的内存状态，不需要这条链路。
 */
import { isTauri } from '@tauri-apps/api/core';

import { callCommand } from './commands';
import type { Snapshot } from './types';

/** 进行中的对齐；多个窗口同时启动时共用一个结果。 */
let pending: Promise<void> | null = null;

/**
 * 启动时对齐共享数据：拉一次快照确认后端已就绪。
 *
 * 失败只写控制台，不阻断界面：界面按各域命令返回的视图渲染。
 *
 * @returns 对齐完成的 Promise。
 */
export function bootstrapSharedData(): Promise<void> {
  pending ??= align();
  return pending;
}

/** 未初始化快照的重试间隔与次数：窗口启动竞态下短暂等待后端恢复完成。 */
const PULL_RETRY_MS = 200;
const PULL_RETRY_MAX = 15;

/** 真正执行对齐。 */
async function align(): Promise<void> {
  if (!isTauri()) return;
  try {
    let snapshot = await callCommand<Snapshot | null>('data_pull');
    // 后端在 setup 前段恢复存档，但窗口 WebView 与它并行；拿到的快照可能
    // 还是未初始化状态，短暂重试等恢复完成，重试耗尽再按空视图渲染。
    for (let attempt = 1; snapshot?.initialized === false && attempt <= PULL_RETRY_MAX; attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, PULL_RETRY_MS));
      snapshot = await callCommand<Snapshot | null>('data_pull');
    }
    if (!snapshot || typeof snapshot !== 'object' || 'ok' in snapshot || snapshot.initialized) {
      return;
    }
    console.warn('[data] 后端存档尚未初始化，界面继续用默认视图');
  } catch (error) {
    console.error('[data] 启动共享数据对齐失败，界面继续用默认视图', {
      operation: 'data_pull',
      error,
    });
  }
}
