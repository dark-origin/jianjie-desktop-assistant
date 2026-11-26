/**
 * 计划任务看板状态镜像：分组、行数、宽度与任务完成数都读这里。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { BoardView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useBoardStore = defineStore('board', () => {
  /** 看板视图；`null` 表示尚未加载。 */
  const state = ref<BoardView | null>(null);

  /** 窗口是否最大化，由 `window://maximized` 事件维护。 */
  const maximized = ref(false);

  /**
   * 整体替换看板视图，供事件与 `also` 下发使用。
   *
   * @param view 新的看板视图。
   */
  function setView(view: unknown): void {
    state.value = view as BoardView;
  }

  registerViewSink('board', setView);

  /** 拉取一次看板视图。 */
  async function load(): Promise<void> {
    const view = asView<BoardView>(await callCommand<unknown>('board.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个看板命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `board` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as BoardView;
    }
    return result as T;
  }

  /**
   * 订阅任务树变更与窗口最大化：看板与今日清单共用同一份任务树算法。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    const offTree = await subscribe<BoardView>(EVENT_NAMES.taskTreeChanged, setView);
    const offMax = await subscribe<boolean>(EVENT_NAMES.windowMaximized, (value) => {
      maximized.value = value;
    });
    return () => {
      offTree();
      offMax();
    };
  }

  return { state, maximized, setView, load, dispatch, onEvent };
});
