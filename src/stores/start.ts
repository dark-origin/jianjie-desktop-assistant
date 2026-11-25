/**
 * store 启动序列：拉全部视图 → 订阅全部事件 → 装上页面内热键。
 *
 * 只由 `App.vue` 在挂载时调用一次，组件不自行加载。顺序按模块依赖排列（外壳最先，
 * 提示条最后），保证其它 store 收到事件时外壳已经能显示提示。
 * Mock 尚未实现的命令会返回失败对象或抛错，此时记录到 {@link startErrors} 并继续，
 * 界面按「未加载」空态渲染，不因单个域失败中断整个应用。
 */
import { ref } from 'vue';

import type { Unsubscribe } from '../api/events';
import { installHotkeys } from '../mock/hotkeys';
import { useBoardStore } from './useBoardStore';
import { useLibraryStore } from './useLibraryStore';
import { usePlayerStore } from './usePlayerStore';
import { useRemindersStore } from './useRemindersStore';
import { useSchedulerStore } from './useSchedulerStore';
import { useSettingsStore } from './useSettingsStore';
import { useShellStore } from './useShellStore';
import { useTemplatesStore } from './useTemplatesStore';
import { useTodayStore } from './useTodayStore';
import { useToastStore } from './useToastStore';

/** 每个 store 都必须提供的两个启动入口。 */
interface StartableStore {
  /** 拉取本域视图。 */
  load(): Promise<void>;
  /** 订阅本域事件，返回取消订阅函数。 */
  onEvent(): Promise<Unsubscribe>;
}

/** 启动过程中失败的域与原因，便于排查尚未实现的 Mock 命令。 */
export const startErrors = ref<string[]>([]);

/** 是否已启动，重复调用直接返回。 */
let started = false;

/** 全部事件的取消订阅函数，供停用与热更新清理。 */
const unsubs: Unsubscribe[] = [];

/** 热键监听的卸载函数。 */
let stopHotkeys: (() => void) | null = null;

/** 把一个失败原因记入 `startErrors`。 */
function recordError(scope: string, error: unknown): void {
  const reason = error instanceof Error ? error.message : String(error);
  startErrors.value.push(`${scope}：${reason}`);
}

/** 按启动顺序取出全部 store。 */
function stores(): StartableStore[] {
  return [
    useShellStore(),
    useSettingsStore(),
    useRemindersStore(),
    useLibraryStore(),
    useTemplatesStore(),
    useBoardStore(),
    useTodayStore(),
    usePlayerStore(),
    useSchedulerStore(),
    useToastStore(),
  ];
}

/**
 * 启动全部 store 与页面内热键；重复调用无副作用。
 */
export async function startStores(): Promise<void> {
  if (started) return;
  started = true;

  const list = stores();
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

  stopHotkeys = installHotkeys();
}

/** 停用全部订阅与热键，主要给测试与热更新清理使用。 */
export function stopStores(): void {
  for (const unsubscribe of unsubs.splice(0)) {
    unsubscribe();
  }
  stopHotkeys?.();
  stopHotkeys = null;
  started = false;
}
