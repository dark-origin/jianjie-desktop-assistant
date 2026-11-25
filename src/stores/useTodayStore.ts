/**
 * 今日任务状态镜像：今日清单、完成数与 Markdown 模式都读这里。
 *
 * 锁屏任务面板与今日窗口同源，因此本视图也会通过 `also` 下发到播放器。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { TodayView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useTodayStore = defineStore('today', () => {
  /** 今日任务视图；`null` 表示尚未加载。 */
  const state = ref<TodayView | null>(null);

  /**
   * 整体替换今日视图，供事件与 `also` 下发使用。
   *
   * @param view 新的今日视图。
   */
  function setView(view: unknown): void {
    state.value = view as TodayView;
  }

  registerViewSink('today', setView);

  /** 拉取一次今日视图。 */
  async function load(): Promise<void> {
    const view = asView<TodayView>(await callCommand<unknown>('today.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个今日任务命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `today` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as TodayView;
    }
    return result as T;
  }

  /**
   * 订阅今日清单变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<TodayView>(EVENT_NAMES.todayChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
