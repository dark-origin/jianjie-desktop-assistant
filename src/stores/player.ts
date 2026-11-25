/**
 * 健康锁屏的状态镜像。
 *
 * 镜像语义：剩余休息时间、当前视频、音量和任务面板都由 Rust 侧驱动，
 * 前端只按快照渲染，不在本地推进倒计时。
 * - `load()`：拉取一次锁屏状态（由调度器提供）；
 * - `dispatch()`：把暂停、切歌、音量、退出意图交给调度器；
 * - `onEvent()`：订阅调度器心跳，用推送刷新倒计时与播放状态。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingScheduler } from '../api/commands';
import { onSchedulerTick, type Unsubscribe } from '../api/events';

export const usePlayerStore = defineStore('player', () => {
  /** Rust 侧锁屏状态；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次锁屏状态。 */
  async function load(): Promise<void> {
    snapshot.value = await pingScheduler();
  }

  /** 把锁屏操作意图交给 Rust；真实命令接入前先用探针命令占位。 */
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
