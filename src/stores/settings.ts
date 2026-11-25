/**
 * 设置中心的状态镜像。
 *
 * 镜像语义：本地只保存 Rust 侧设置快照的副本，不做任何业务判断。
 * - `load()`：拉取一次快照填充本地状态；
 * - `dispatch()`：把用户意图交给 Rust，结果通过事件回流，不在本地推测；
 * - `onEvent()`：订阅 Rust 推送，把最新快照写回本地。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingSettings } from '../api/commands';
import { onSettingsChanged, type Unsubscribe } from '../api/events';

export const useSettingsStore = defineStore('settings', () => {
  /** Rust 侧设置的本地副本；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次设置快照。 */
  async function load(): Promise<void> {
    snapshot.value = await pingSettings();
  }

  /** 把改动意图交给 Rust；真实命令接入前先用探针命令占位。 */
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
