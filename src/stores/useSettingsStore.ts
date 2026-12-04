/**
 * 设置中心状态镜像：设置草稿、脏标记与只读信息都读这里。
 *
 * 保存/应用/取消的语义由 Mock 计算，本 store 只负责替换视图。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { SettingsView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useSettingsStore = defineStore('settings', () => {
  /** 设置中心视图；`null` 表示尚未加载。 */
  const state = ref<SettingsView | null>(null);

  /**
   * 整体替换设置视图，供事件与 `also` 下发使用。
   *
   * @param view 新的设置视图。
   */
  function setView(view: unknown): void {
    state.value = view as SettingsView;
  }

  registerViewSink('settings', setView);

  /** 拉取一次设置视图。 */
  async function load(): Promise<void> {
    const view = asView<SettingsView>(await callCommand<unknown>('settings.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个设置命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `settings` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as SettingsView;
    }
    return result as T;
  }

  /**
   * 订阅设置变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<SettingsView>(EVENT_NAMES.settingsChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
