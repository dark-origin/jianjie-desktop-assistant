/**
 * 提醒管理的状态镜像。
 *
 * 镜像语义：提醒列表、当前选中项与未保存标记都以 Rust 侧快照为准，
 * 前端只负责转发意图与回填快照。
 * - `load()`：拉取一次提醒快照；
 * - `dispatch()`：把新增、修改、删除、启停等意图交给 Rust；
 * - `onEvent()`：订阅提醒变更事件并写回本地。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingReminder } from '../api/commands';
import { onReminderChanged, type Unsubscribe } from '../api/events';

export const useReminderStore = defineStore('reminder', () => {
  /** Rust 侧提醒快照；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次提醒快照。 */
  async function load(): Promise<void> {
    snapshot.value = await pingReminder();
  }

  /** 把提醒改动意图交给 Rust；真实命令接入前先用探针命令占位。 */
  async function dispatch(): Promise<void> {
    snapshot.value = await pingReminder();
  }

  /** 订阅提醒变更事件，返回取消订阅函数。 */
  async function onEvent(): Promise<Unsubscribe> {
    return onReminderChanged((payload) => {
      snapshot.value = payload;
    });
  }

  return { snapshot, load, dispatch, onEvent };
});
