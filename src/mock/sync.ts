/**
 * 跨窗口共享数据同步。
 *
 * 六个共享域（设置、提醒、内容库、模板、看板、今日清单）只存在 Rust 一侧。
 * 本文件负责三件事：
 *
 * 1. 启动时拉快照，没初始化过就把本地基准数据交上去；
 * 2. 每条 Mock 命令执行前后比较共享域，有变化就带版本号提交；
 * 3. 版本冲突时用后端快照覆盖本地、重放一次命令，仍冲突就报错。
 *
 * 命令执行期间产生的提示条先暂存，提交成功后再发，避免重放导致重复弹窗。
 */
import { isTauri } from '@tauri-apps/api/core';

import { callCommand, sendNative } from '../api/commands';
import { EVENT_NAMES, onEvent } from '../api/events';
import type { DataChangedPayload, Snapshot, ToastConfig, ToastItem, ToastKind } from '../api/types';
import { emit } from './emitter';
import { registerRepublisher, republishAll, republishEverything } from './republish';
import { state } from './state';

/** 六个共享域的名字，与后端 `DOMAINS` 一致。 */
const DOMAINS = ['settings', 'reminders', 'library', 'templates', 'board', 'today'] as const;

/** 本窗口的标识，用于忽略自己提交触发的广播。 */
const WINDOW_ID = `win-${Math.random().toString(36).slice(2, 8)}`;

/** 本地镜像的版本号。 */
let revision = 0;

/** 是否已经和后端对齐过。 */
let ready = false;

/** 待发的提示条，提交成功后再真正推出去。 */
let pendingToasts: ToastConfig[] = [];

/** 浏览器环境下的提示条自增序号。 */
let localToastSeq = 0;

/** 浏览器环境下的提示条列表；Tauri 里由 Rust 维护队列。 */
const localToasts: ToastItem[] = [];

/**
 * 读取本地提示条列表，供调试接口把旧字段映射回来。
 *
 * @returns 当前的提示条数组。
 */
export function localToastList(): ToastItem[] {
  return localToasts;
}

/**
 * 往本地队列推一条提示条并广播，按驻留时长自动移除。
 *
 * @param cfg 提示条参数。
 * @returns 新建的那一条。
 */
export function pushLocalToast(cfg: ToastConfig): ToastItem {
  localToastSeq += 1;
  const item: ToastItem = {
    id: `toast-${Date.now().toString(36)}-${localToastSeq}`,
    kind: (cfg.kind ?? 'ok') as ToastKind,
    title: cfg.title,
    body: cfg.body ?? '',
    sticky: cfg.sticky ?? false,
    actionLabel: cfg.actionLabel ?? null,
    actionAct: cfg.actionAct ?? null,
    actionArgs: cfg.actionArgs,
  };
  localToasts.push(item);
  emit(EVENT_NAMES.toastChanged, [...localToasts]);
  const delay = item.sticky ? 9000 : 5200;
  setTimeout(() => dismissLocalToast(item.id), delay);
  return item;
}

/**
 * 按 id 从本地队列移除一条提示条。
 *
 * @param id 提示条 id。
 * @returns 确实移掉了这一条时为 `true`。
 */
export function dismissLocalToast(id: string): boolean {
  const index = localToasts.findIndex((entry) => entry.id === id);
  if (index < 0) return false;
  localToasts.splice(index, 1);
  emit(EVENT_NAMES.toastChanged, [...localToasts]);
  return true;
}

/**
 * 是否运行在 Tauri 里。
 *
 * @returns 在桌面应用里为 `true`。
 */
export function inTauri(): boolean {
  return isTauri();
}

/**
 * 把共享域从本地状态里取出来，组装成后端要的形状。
 *
 * @returns 六个共享域。
 */
export function snapshotShared(): NonNullable<Snapshot['data']> {
  return {
    configSaved: state.configSaved,
    configApplied: state.configApplied,
    remindersSaved: state.remindersSaved,
    library: { items: state.library.items, defaultVideoId: state.library.defaultVideoId },
    templates: state.templates,
    board: { lanes: state.board.lanes, lines: state.board.lines, laneWidth: state.board.laneWidth },
    today: { items: state.today.items },
  };
}

/**
 * 把后端快照写回本地状态。
 *
 * @param data 六个共享域。
 */
export function applyShared(data: NonNullable<Snapshot['data']>): void {
  state.configSaved = data.configSaved;
  state.configApplied = data.configApplied;
  state.remindersSaved = data.remindersSaved;
  state.library.items = data.library.items;
  state.library.defaultVideoId = data.library.defaultVideoId;
  state.templates = data.templates as typeof state.templates;
  state.board.lanes = data.board.lanes as typeof state.board.lanes;
  state.board.lines = data.board.lines;
  state.board.laneWidth = data.board.laneWidth;
  state.today.items = data.today.items as typeof state.today.items;
}

/**
 * 取当前共享域的指纹，用来判断命令有没有改动它们。
 *
 * @returns 六个域的 JSON 串。
 */
function fingerprint(): string {
  return JSON.stringify(snapshotShared());
}

/**
 * 启动时对齐后端数据；浏览器环境直接跳过。
 *
 * @returns 对齐完成后的 Promise。
 */
export async function initSync(): Promise<void> {
  if (!inTauri() || ready) {
    return;
  }
  const snapshot = await callCommand<Snapshot>('data_pull');
  if (!snapshot || typeof snapshot !== 'object' || 'ok' in snapshot) {
    console.warn('[sync] 拉取共享数据失败，继续用本地基准数据');
    ready = true;
    return;
  }
  if (snapshot.initialized && snapshot.data) {
    applyShared(snapshot.data);
    revision = snapshot.revision;
  } else {
    const created = await callCommand<Snapshot>('data_init', { data: snapshotShared() });
    if (created && typeof created === 'object' && !('ok' in created)) {
      revision = created.revision;
    }
  }
  ready = true;
  republishEverything();
  await onEvent<DataChangedPayload>(EVENT_NAMES.dataChanged, (payload) => {
    if (payload.source === WINDOW_ID) {
      return;
    }
    if (payload.data) {
      applyShared(payload.data);
      revision = payload.revision;
      republishAll(DOMAINS);
    }
  });
}

/**
 * 把一条提示条排进待发队列；浏览器环境直接推到本地队列。
 *
 * @param cfg 提示条参数。
 */
export function queueToast(cfg: ToastConfig): void {
  if (inTauri()) {
    pendingToasts.push(cfg);
    return;
  }
  pushLocalToast(cfg);
}

/**
 * 把待发提示条真正推出去，清空队列。
 */
export function flushToasts(): void {
  if (!inTauri()) {
    pendingToasts = [];
    return;
  }
  const list = pendingToasts;
  pendingToasts = [];
  for (const cfg of list) {
    sendNative('toast_push', { cfg });
  }
}

/**
 * 提交共享域；版本冲突时返回 `stale` 快照。
 *
 * @param before 命令执行前的指纹。
 * @returns 是否还需要重放命令；`'retry'` 表示已用后端快照覆盖本地。
 */
async function commitIfChanged(before: string): Promise<'ok' | 'retry' | 'conflict'> {
  const after = fingerprint();
  if (after === before) {
    return 'ok';
  }
  const result = await callCommand<unknown>('data_commit', {
    baseRevision: revision,
    data: snapshotShared(),
  });
  if (result && typeof result === 'object' && 'ok' in result && result.ok === false) {
    const failure = result as { code?: string; stale?: Snapshot };
    if (failure.code === 'stale' && failure.stale?.data) {
      applyShared(failure.stale.data);
      revision = failure.stale.revision;
      return 'retry';
    }
    return 'conflict';
  }
  if (result && typeof result === 'object' && 'revision' in result) {
    revision = Number(result.revision);
  }
  return 'ok';
}

/**
 * 包一层 Mock 命令：执行 → 提交共享域 → 推提示条。
 *
 * 命令执行前记下指纹；提交遇到版本冲突时用后端快照覆盖本地并重放一次。
 *
 * @param run 真正执行命令的函数。
 * @returns 命令返回值；两次都冲突时返回失败对象。
 */
export async function withSync<T>(run: () => Promise<T>): Promise<T | { ok: false; code: string; message: string }> {
  if (!inTauri()) {
    const result = await run();
    flushToasts();
    return result;
  }
  for (let attempt = 0; attempt < 2; attempt += 1) {
    // 本次尝试开始前的长度：重放或失败时回滚本次产生的待发提示条，避免重放重复弹窗。
    const mark = pendingToasts.length;
    const before = fingerprint();
    const result = await run();
    const outcome = await commitIfChanged(before);
    if (outcome === 'ok') {
      flushToasts();
      return result;
    }
    pendingToasts.length = mark;
    if (outcome === 'conflict') {
      return { ok: false, code: 'stale', message: '数据已被其它窗口修改，请重试' };
    }
    republishAll(DOMAINS);
  }
  return { ok: false, code: 'stale', message: '数据已被其它窗口修改，请重试' };
}

/**
 * 重发全部域的视图，供提交成功后调用。
 */
export function afterCommit(): void {
  republishAll(DOMAINS);
}

/**
 * 登记一个域的重发函数，转调 `republish.ts`。
 *
 * @param domain 域名。
 * @param fn 重发函数。
 */
export function onDomainChanged(domain: string, fn: () => void): void {
  registerRepublisher(domain, fn);
}
