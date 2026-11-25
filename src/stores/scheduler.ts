/**
 * 提醒调度的状态镜像。
 *
 * 镜像语义：下一次触发时间、暂停原因与暂停截止时刻全部由 Rust 计算，
 * 前端只展示，不在本地推导。
 * - `load()`：拉取一次调度状态；
 * - `dispatch()`：把暂停、恢复、重算等意图交给 Rust；
 * - `onEvent()`：订阅调度器心跳，按推送刷新展示。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingScheduler } from '../api/commands';
import { onSchedulerTick, type Unsubscribe } from '../api/events';

export const useSchedulerStore = defineStore('scheduler', () => {
  /** Rust 侧调度状态；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次调度状态。 */
  async function load(): Promise<void> {
    snapshot.value = await pingScheduler();
  }

  /** 把暂停或恢复意图交给 Rust；真实命令接入前先用探针命令占位。 */
  async function dispatch(): Promise<void> {
    snapshot.value = await pingScheduler();
  }

  /** 订阅调度器心跳，返回取消订阅函数。 */
  async function onEvent(): Promise<Unsubscribe> {
    return onSchedulerTick((payload) => {
      snapshot.value = payload;
    });
  }

  return { snapshot, load, dispatch, onEvent };
});
