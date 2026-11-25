/**
 * 健康锁屏状态镜像：播放器可见性、计时、任务面板与完成层都读这里。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { PlayerView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const usePlayerStore = defineStore('player', () => {
  /** 播放器视图；`null` 表示尚未加载。 */
  const state = ref<PlayerView | null>(null);

  /**
   * 整体替换播放器视图，供事件与 `also` 下发使用。
   *
   * @param view 新的播放器视图。
   */
  function setView(view: unknown): void {
    state.value = view as PlayerView;
  }

  registerViewSink('player', setView);

  /** 拉取一次播放器视图。 */
  async function load(): Promise<void> {
    const view = asView<PlayerView>(await callCommand<unknown>('player.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个播放器命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `player` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as PlayerView;
    }
    return result as T;
  }

  /**
   * 订阅播放器变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<PlayerView>(EVENT_NAMES.playerChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
