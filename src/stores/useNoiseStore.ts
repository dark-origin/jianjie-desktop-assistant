/**
 * 背景音乐状态镜像：声源列表与默认声源都读这里。
 *
 * 声源目录由原生侧维护，本 store 只做两件事：把 `noise_get` 的视图存下来，
 * 把导入/删除/设默认的返回视图覆盖到本地；命令失败时保留旧视图并写一条控制台告警。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { NoiseView } from '../api/types';
import { asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useNoiseStore = defineStore('noise', () => {
  /** 背景音乐视图；`null` 表示尚未加载。 */
  const state = ref<NoiseView | null>(null);

  /**
   * 整体替换背景音乐视图，供事件与 `also` 下发使用。
   *
   * @param view 新的背景音乐视图。
   */
  function setView(view: unknown): void {
    state.value = view as NoiseView;
  }

  registerViewSink('noise', setView);

  /** 拉取一次背景音乐视图。 */
  async function load(): Promise<void> {
    const view = asView<NoiseView>(await callCommand<unknown>('noise_get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个背景音乐命令，并用返回视图覆盖本地状态。
   *
   * 导入、删除与设默认都可能被原生侧拒绝（文件不可读、内置项不可删），
   * 失败对象不带视图，此时保留旧列表并写控制台告警，界面由调用方自行提示。
   *
   * @param name 命令 id，取值 `noise_import` / `noise_delete` / `noise_default`。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    // 导入会弹出系统文件对话框，可能停留很久，不设超时；其它命令走默认超时。
    const timeoutMs = name === 'noise_import' ? 0 : undefined;
    const result = await callCommand<unknown>(name, args, timeoutMs);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      state.value = decoded.view as unknown as NoiseView;
    } else if (result && typeof result === 'object' && 'ok' in result && result.ok === false) {
      const code = 'code' in result && typeof result.code === 'string' ? result.code : 'unknown';
      const message = 'message' in result && typeof result.message === 'string' ? result.message : '';
      console.warn(`背景音乐命令失败：${name}（${code}）${message}`);
    }
    return result as T;
  }

  /**
   * 订阅背景音乐变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<NoiseView>(EVENT_NAMES.noiseChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
