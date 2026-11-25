/**
 * 提示条状态镜像：任务栏右下角的提示条堆叠。
 *
 * 新增提示条由 Mock 主动推送 `toast://push`，本 store 只负责追加与整体替换。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { ToastItem } from '../api/types';
import { applyAlsoViews, registerViewSink } from './viewSink';

export const useToastStore = defineStore('toast', () => {
  /** 当前显示的提示条，按出现顺序排列。 */
  const state = ref<ToastItem[]>([]);

  /**
   * 整体替换提示条列表，供 `also` 下发使用。
   *
   * @param view 新的提示条列表。
   */
  function setView(view: unknown): void {
    state.value = view as ToastItem[];
  }

  registerViewSink('toast', setView);

  /** 拉取一次提示条列表。 */
  async function load(): Promise<void> {
    const list = await callCommand<unknown>('toast.get');
    if (Array.isArray(list)) state.value = list as ToastItem[];
  }

  /**
   * 执行一个提示条命令，并把返回结果整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `toast` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    if (Array.isArray(result)) {
      state.value = result as ToastItem[];
    } else if (result !== null && typeof result === 'object') {
      const { also, ...view } = result as Record<string, unknown>;
      applyAlsoViews(also);
      if (Array.isArray(view.toasts)) state.value = view.toasts as ToastItem[];
    }
    return result as T;
  }

  /**
   * 订阅提示条推送与外壳视图：推送负责追加，外壳视图负责同步自动移除后的列表。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    const offPush = await subscribe<ToastItem>(EVENT_NAMES.toastPush, (item) => {
      state.value = [...state.value, item];
    });
    const offShell = await subscribe<{ toasts: ToastItem[] }>(EVENT_NAMES.shellChanged, (view) => {
      if (Array.isArray(view.toasts)) state.value = view.toasts;
    });
    return () => {
      offPush();
      offShell();
    };
  }

  return { state, setView, load, dispatch, onEvent };
});
