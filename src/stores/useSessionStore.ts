/**
 * 会话状态镜像：预提醒卡、弹窗卡与整屏预览页都读这里。
 *
 * 会话由后端的调度与命令决定，本 store 只保存一份视图、转发动作命令；
 * 倒计时数字也来自后端，界面不再自己计时（避免窗口隐藏时定时器停摆）。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { SessionView } from '../api/types';
import { registerViewSink } from './viewSink';

export const useSessionStore = defineStore('session', () => {
  /** 当前会话视图；`null` 表示尚未加载。 */
  const state = ref<SessionView | null>(null);

  /**
   * 整体替换会话视图。
   *
   * @param view 新的会话视图。
   */
  function setView(view: unknown): void {
    state.value = view as SessionView;
  }

  registerViewSink('session', setView);

  /** 拉取一次会话视图。 */
  async function load(): Promise<void> {
    const view = await callCommand<SessionView | null>('session_get');
    if (view && typeof view === 'object' && view.kind) state.value = view;
  }

  /**
   * 执行一条会话命令；状态只由 `session://changed` 更新，返回值不使用。
   *
   * @param name 命令 id，取值为 `session_*`。
   * @param args 命令入参。
   * @returns 命令原始返回值。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    return callCommand<T>(name, args);
  }

  /**
   * 订阅会话变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<SessionView>(EVENT_NAMES.sessionChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
