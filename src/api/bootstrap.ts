/**
 * 六个共享域的启动对齐。
 *
 * 桌面端存档由 Rust 在启动时恢复；首次启动没有存档时后端保持未初始化，
 * 需要前端把基准数据交上去播种（`data_init`），后续提交与落盘都由 Rust 命令
 * 自己完成（`ui::finish` → 版本号 +1 → 写盘 → 广播）。
 *
 * 浏览器 Mock 用自己的内存状态，不需要这条链路。
 */
import { isTauri } from '@tauri-apps/api/core';

import { callCommand } from './commands';
import { buildSharedSeed } from './seed';
import type { Snapshot } from './types';

/** 进行中的对齐；多个窗口同时启动时共用一个结果。 */
let pending: Promise<void> | null = null;

/**
 * 启动时对齐共享数据：先拉快照，未初始化时用基准数据播种。
 *
 * 失败只写控制台，不阻断界面：界面按各域命令返回的视图渲染，后端未初始化时
 * 命令返回默认视图。
 *
 * @returns 对齐完成的 Promise。
 */
export function bootstrapSharedData(): Promise<void> {
  pending ??= align();
  return pending;
}

/** 真正执行对齐。 */
async function align(): Promise<void> {
  if (!isTauri()) return;
  try {
    const snapshot = await callCommand<Snapshot | null>('data_pull');
    if (!snapshot || typeof snapshot !== 'object' || 'ok' in snapshot || snapshot.initialized) {
      return;
    }
    const created = await callCommand<Snapshot | null>('data_init', { data: buildSharedSeed() });
    if (!created || typeof created !== 'object' || 'ok' in created) {
      console.warn('[data] 首次播种失败，界面继续用默认视图');
    }
  } catch (error) {
    console.warn('[data] 启动对齐失败，界面继续用默认视图', error);
  }
}
