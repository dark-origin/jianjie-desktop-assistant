/** 调度状态镜像：暂停来源、状态文字与下次触发表。
 *
 * 调度规则全在后端，本 store 只做三件事：拉取、转发暂停与恢复、订阅变更。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { SchedulerView } from '../api/types';
import { state as mockState } from '../mock/state';
import { registerViewSink } from './viewSink';

export const useSchedulerStore = defineStore('scheduler', () => {
  /** 调度视图；`null` 表示尚未加载。 */
  const state = ref<SchedulerView | null>(null);

  /**
   * 整体替换调度视图，同时把镜像写进 Mock 状态。
   *
   * Mock 侧的状态文字（设置页、托盘菜单）都读 `state.schedulerView`，
   * 这里写入后两边看到的是同一份数据。
   *
   * @param view 新的调度视图。
   */
  function setView(view: unknown): void {
    if (!view || typeof view !== 'object' || !('paused' in view)) return;
    const next = view as SchedulerView;
    state.value = next;
    mockState.schedulerView = next;
  }

  registerViewSink('scheduler', setView);

  /** 拉取一次调度视图。 */
  async function load(): Promise<void> {
    const view = await callCommand<SchedulerView | null>('scheduler_get');
    if (view && typeof view === 'object' && 'paused' in view) state.value = view;
  }

  /**
   * 执行一条调度命令，并把返回视图整体替换到本 store。
   *
   * @param name `scheduler_pause` 或 `scheduler_resume`。
   * @param args 命令入参。
   * @returns 命令原始返回值。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    if (result && typeof result === 'object' && 'paused' in result) {
      state.value = result as SchedulerView;
    }
    return result as T;
  }

  /**
   * 订阅调度视图变更。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<SchedulerView>(EVENT_NAMES.schedulerChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
