/**
 * 视频弹窗状态镜像：从弹窗提醒卡的缩略条打开的小播放窗口。
 *
 * 弹窗只在 `popup` 窗口内使用，状态留在前端；与共享数据无关。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { VideoModalView } from '../api/types';
import { registerViewSink } from './viewSink';

export const useVideoModalStore = defineStore('videoModal', () => {
  /** 视频弹窗状态；`null` 表示尚未加载。 */
  const state = ref<VideoModalView | null>(null);

  /**
   * 整体替换视频弹窗状态。
   *
   * @param view 新的弹窗状态。
   */
  function setView(view: unknown): void {
    if (view && typeof view === 'object' && 'open' in view) {
      state.value = view as VideoModalView;
    }
  }

  registerViewSink('videoModal', setView);

  /** 拉取一次视频弹窗状态（随 `pages.get` 一起下发）。 */
  async function load(): Promise<void> {
    const view = await callCommand<{ video?: VideoModalView } | null>('pages.get');
    if (view && typeof view === 'object' && view.video) state.value = view.video;
  }

  /**
   * 执行一条视频弹窗命令（打开、关闭、播放控制）。
   *
   * @param name 命令 id，取值为 `video-open` 或 `vm-*`。
   * @param args 命令入参。
   * @returns 命令原始返回值。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    return callCommand<T>(name, args);
  }

  /**
   * 订阅弹窗状态变更。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<VideoModalView>(EVENT_NAMES.videoModalChanged, setView);
  }

  return { state, setView, load, dispatch, onEvent };
});
