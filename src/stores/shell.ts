/**
 * 任务栏与托盘的状态镜像。
 *
 * 镜像语义：当前显示的主窗口、暂停状态文案、托盘圆点状态都由 Rust 侧决定，
 * 前端只按快照高亮与换色。
 * - `load()`：拉取一次壳层状态（当前随设置快照下发）；
 * - `dispatch()`：把打开窗口、最小化、退出意图交给 Rust；
 * - `onEvent()`：订阅设置变更事件，窗口与暂停状态随之刷新。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingSettings } from '../api/commands';
import { onSettingsChanged, type Unsubscribe } from '../api/events';

export const useShellStore = defineStore('shell', () => {
  /** Rust 侧壳层状态；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次壳层状态。 */
  async function load(): Promise<void> {
    snapshot.value = await pingSettings();
  }

  /** 把窗口与退出意图交给 Rust；真实命令接入前先用探针命令占位。 */
  async function dispatch(): Promise<void> {
    snapshot.value = await pingSettings();
  }

  /** 订阅设置变更事件，返回取消订阅函数。 */
  async function onEvent(): Promise<Unsubscribe> {
    return onSettingsChanged((payload) => {
      snapshot.value = payload;
    });
  }

  return { snapshot, load, dispatch, onEvent };
});
