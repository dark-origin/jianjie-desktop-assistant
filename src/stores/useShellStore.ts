/**
 * 应用外壳状态镜像：任务栏窗口高亮、暂停胶囊、托盘菜单与提示条都读这里。
 *
 * 本 store 只做三件事：拉取 `ShellView`、转发命令、订阅壳层事件；
 * 任何状态文字与高亮判定都由 Mock（Rust 完成后是命令层）算好。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { ShellView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useShellStore = defineStore('shell', () => {
  /** 壳层视图；`null` 表示尚未加载。 */
  const state = ref<ShellView | null>(null);

  /**
   * 整体替换壳层视图，供事件与 `also` 下发使用。
   *
   * @param view 新的壳层视图。
   */
  function setView(view: unknown): void {
    state.value = view as ShellView;
  }

  registerViewSink('shell', setView);

  /** 拉取一次壳层视图。 */
  async function load(): Promise<void> {
    const view = asView<ShellView>(await callCommand<unknown>('shell.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个外壳命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `shell` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as ShellView;
    }
    return result as T;
  }

  /**
   * 订阅壳层变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<ShellView>(EVENT_NAMES.shellChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
