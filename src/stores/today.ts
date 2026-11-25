/**
 * 今日任务的状态镜像。
 *
 * 镜像语义：今日清单和计划看板共用 Rust 侧同一份任务树，前端不单独保存副本，
 * 也不在本地做连带勾选或排序。
 * - `load()`：拉取一次任务快照（与看板同一通道）；
 * - `dispatch()`：把添加、勾选、删除意图交给 Rust；
 * - `onEvent()`：订阅任务树变更事件，锁屏面板的改动也会推到这里。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingTask } from '../api/commands';
import { onTaskTreeChanged, type Unsubscribe } from '../api/events';

export const useTodayStore = defineStore('today', () => {
  /** Rust 侧任务快照；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次今日任务快照。 */
  async function load(): Promise<void> {
    snapshot.value = await pingTask();
  }

  /** 把今日任务改动交给 Rust；真实命令接入前先用探针命令占位。 */
  async function dispatch(): Promise<void> {
    snapshot.value = await pingTask();
  }

  /** 订阅任务树变更事件，返回取消订阅函数。 */
  async function onEvent(): Promise<Unsubscribe> {
    return onTaskTreeChanged((payload) => {
      snapshot.value = payload;
    });
  }

  return { snapshot, load, dispatch, onEvent };
});
