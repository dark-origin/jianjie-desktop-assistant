/**
 * 内容库状态镜像：视频与背景图共用一份视图，默认锁屏视频也在其中。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { LibraryView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useLibraryStore = defineStore('library', () => {
  /** 内容库视图；`null` 表示尚未加载。 */
  const state = ref<LibraryView | null>(null);

  /**
   * 整体替换内容库视图，供事件与 `also` 下发使用。
   *
   * @param view 新的内容库视图。
   */
  function setView(view: unknown): void {
    state.value = view as LibraryView;
  }

  registerViewSink('library', setView);

  /** 拉取一次内容库视图。 */
  async function load(): Promise<void> {
    const view = asView<LibraryView>(await callCommand<unknown>('library.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个内容库命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `library` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(
    name: string,
    args?: Record<string, unknown>,
    timeoutMs?: number,
  ): Promise<T> {
    // 导入会弹出系统文件对话框，可能停留很久，不设超时；其它命令走默认超时。
    const result = await callCommand<unknown>(name, args, name === 'lib-import' ? 0 : timeoutMs);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as LibraryView;
    }
    return result as T;
  }

  /**
   * 订阅内容库变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<LibraryView>(EVENT_NAMES.libraryChanged, setView);
  }

  /** 触发一次内容目录重扫；扫描完成后由 `library://changed` 刷新列表。 */
  async function rescan(): Promise<void> {
    await callCommand('lib-rescan');
  }

  return { state, setView, load, dispatch, onEvent, rescan };
});
