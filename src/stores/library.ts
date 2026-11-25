/**
 * 内容库的状态镜像。
 *
 * 镜像语义：视频与背景图的列表、默认锁屏视频都由 Rust 侧维护，
 * 前端只在本地镜像，不做随机轮换或改绑判断。
 * - `load()`：拉取一次内容库快照；
 * - `dispatch()`：把导入、改标题、设为锁屏视频、删除交给 Rust；
 * - `onEvent()`：订阅内容库变更事件。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { pingLibrary } from '../api/commands';
import { onLibraryChanged, type Unsubscribe } from '../api/events';

export const useLibraryStore = defineStore('library', () => {
  /** Rust 侧内容库快照；null 表示尚未加载。 */
  const snapshot = ref<unknown>(null);

  /** 拉取一次内容库快照。 */
  async function load(): Promise<void> {
    snapshot.value = await pingLibrary();
  }

  /** 把内容库改动交给 Rust；真实命令接入前先用探针命令占位。 */
  async function dispatch(): Promise<void> {
    snapshot.value = await pingLibrary();
  }

  /** 订阅内容库变更事件，返回取消订阅函数。 */
  async function onEvent(): Promise<Unsubscribe> {
    return onLibraryChanged((payload) => {
      snapshot.value = payload;
    });
  }

  return { snapshot, load, dispatch, onEvent };
});
