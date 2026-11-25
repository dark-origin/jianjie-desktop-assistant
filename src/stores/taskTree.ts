/**
 * 计划任务看板的状态镜像。
 *
 * 镜像语义：分组与任务树是 Rust 侧的唯一副本，前端只在本地镜像，
 * 勾选、层级调整、分组重排都先转发再等事件回流。
 * - `load()`：拉取一次看板快照；
 * - `dispatch()`：把分组与任务改动交给 Rust；
 * - `onEvent()`：订阅任务树变更事件。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingTask } from '../api/commands';
import { onTaskTreeChanged, type Unsubscribe } from '../api/events';

export const useTaskTreeStore = defineStore('taskTree', () => {
  /** Rust 侧看板快照；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次看板快照。 */
  async function load(): Promise<void> {
    snapshot.value = await pingTask();
  }

  /** 把分组或任务改动交给 Rust；真实命令接入前先用探针命令占位。 */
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
