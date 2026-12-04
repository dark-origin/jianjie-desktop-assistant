/**
 * 提示条状态镜像：整个列表由后端推送。
 *
 * 驻留计时在 Rust 里跑，本 store 不再自己算超时；叉掉一条走原生命令。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { ToastItem } from '../api/types';
import { registerViewSink } from './viewSink';

export const useToastStore = defineStore('toast', () => {
  /** 当前显示的提示条，按出现顺序排列。 */
  const state = ref<ToastItem[]>([]);

  /**
   * 整体替换提示条列表。
   *
   * @param view 新的提示条列表。
   */
  function setView(view: unknown): void {
    if (Array.isArray(view)) state.value = view as ToastItem[];
  }

  registerViewSink('toast', setView);

  /** 拉取一次提示条列表。 */
  async function load(): Promise<void> {
    const list = await callCommand<unknown>('toast_list');
    if (Array.isArray(list)) state.value = list as ToastItem[];
  }

  /**
   * 执行一条提示条命令（关闭或上报尺寸）。
   *
   * @param name 命令 id。
   * @param args 命令入参。
   * @returns 命令原始返回值。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    return callCommand<T>(name, args);
  }

  /**
   * 订阅提示条列表变更。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<ToastItem[]>(EVENT_NAMES.toastChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
