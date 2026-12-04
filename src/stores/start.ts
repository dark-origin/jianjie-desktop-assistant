/**
 * store 启动序列：按窗口拉需要的视图，再订阅事件。
 *
 * 一个进程里现在有七个窗口，每个窗口只加载自己要显示的域：设置中心不需要看板，
 * 锁屏不需要模板。这样窗口之间的数据面互不牵连，也避免一个域的报错拖垮整窗。
 */
import { ref } from 'vue';

import { bootstrapSharedData } from '../api/bootstrap';
import type { Unsubscribe } from '../api/events';
import { useBoardStore } from './useBoardStore';
import { useLibraryStore } from './useLibraryStore';
import { useNoiseStore } from './useNoiseStore';
import { usePlayerStore } from './usePlayerStore';
import { useRemindersStore } from './useRemindersStore';
import { useSchedulerStore } from './useSchedulerStore';
import { useSessionStore } from './useSessionStore';
import { useSettingsStore } from './useSettingsStore';
import { useShellStore } from './useShellStore';
import { useTemplatesStore } from './useTemplatesStore';
import { useTodayStore } from './useTodayStore';
import { useToastStore } from './useToastStore';
import { useVideoModalStore } from './useVideoModalStore';

/** 每个 store 都必须提供的两个启动入口。 */
interface StartableStore {
  /** 拉取本域视图。 */
  load(): Promise<void>;
  /** 订阅本域事件，返回取消订阅函数。 */
  onEvent(): Promise<Unsubscribe>;
}

/** 本窗口标识，`dev` 表示浏览器联调台。 */
export type WindowLabel =
  | 'today'
  | 'settings'
  | 'board'
  | 'prelock'
  | 'popup'
  | 'lock'
  | 'toast'
  | 'tray'
  | 'video'
  | 'dev';

/** 启动过程中失败的域与原因，便于排查尚未实现的命令。 */
export const startErrors = ref<string[]>([]);

/** 是否已启动，重复调用直接返回。 */
let started = false;

/** 全部事件的取消订阅函数，供停用与热更新清理。 */
const unsubs: Unsubscribe[] = [];

/** 把一个失败原因记入 `startErrors`。 */
function recordError(scope: string, error: unknown): void {
  const reason = error instanceof Error ? error.message : String(error);
  console.error('[stores] 启动步骤失败', { scope, error, reason });
  startErrors.value.push(`${scope}：${reason}`);
}

/**
 * 按窗口取需要启动的 store。
 *
 * @param label 窗口标识。
 * @returns 该窗口要加载的 store 列表。
 */
function storesFor(label: WindowLabel): StartableStore[] {
  const base: StartableStore[] = [useShellStore(), useSettingsStore(), useSchedulerStore()];
  switch (label) {
    case 'settings':
      return [...base, useRemindersStore(), useLibraryStore(), useTemplatesStore(), useNoiseStore()];
    case 'board':
      return [...base, useBoardStore()];
    case 'today':
      return [...base, useTodayStore(), useTemplatesStore()];
    case 'popup':
      return [...base, useSessionStore(), useVideoModalStore()];
    case 'prelock':
      return [...base, useSessionStore()];
    case 'lock':
      return [...base, usePlayerStore(), useSessionStore(), useTodayStore()];
    case 'toast':
      return [...base, useToastStore()];
    case 'video':
      return [...base, useVideoModalStore()];
    case 'tray':
      return [...base];
    case 'dev':
    default:
      return [
        ...base,
        useRemindersStore(),
        useLibraryStore(),
        useTemplatesStore(),
        useNoiseStore(),
        useBoardStore(),
        useTodayStore(),
        usePlayerStore(),
        useSessionStore(),
        useVideoModalStore(),
        useToastStore(),
      ];
  }
}

/**
 * 启动本窗口需要的 store；重复调用无副作用。
 *
 * @param label 窗口标识，决定加载哪些域。
 */
export async function startStores(label: WindowLabel = 'dev'): Promise<void> {
  if (started) return;
  started = true;

  // 桌面端先对齐共享数据，首次启动时把基准播种进 Rust，之后各域视图才有内容可读。
  if (label !== 'dev') {
    await bootstrapSharedData();
  }

  const list = storesFor(label);
  for (const store of list) {
    try {
      await store.load();
    } catch (error) {
      recordError('加载视图失败', error);
    }
  }

  for (const store of list) {
    try {
      unsubs.push(await store.onEvent());
    } catch (error) {
      recordError('订阅事件失败', error);
    }
  }
}

/** 停用全部订阅，主要给测试与热更新清理使用。 */
export function stopStores(): void {
  for (const unsubscribe of unsubs.splice(0)) {
    unsubscribe();
  }
  started = false;
}
