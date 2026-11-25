/**
 * 提醒管理状态镜像：提醒列表与当前选中项都读这里。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { RemindersView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useRemindersStore = defineStore('reminders', () => {
  /** 提醒管理视图；`null` 表示尚未加载。 */
  const state = ref<RemindersView | null>(null);

  /**
   * 整体替换提醒视图，供事件与 `also` 下发使用。
   *
   * @param view 新的提醒视图。
   */
  function setView(view: unknown): void {
    state.value = view as RemindersView;
  }

  registerViewSink('reminders', setView);

  /** 拉取一次提醒视图。 */
  async function load(): Promise<void> {
    const view = asView<RemindersView>(await callCommand<unknown>('reminders.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个提醒命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `reminders` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as RemindersView;
    }
    return result as T;
  }

  /**
   * 订阅提醒变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<RemindersView>(EVENT_NAMES.reminderChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
