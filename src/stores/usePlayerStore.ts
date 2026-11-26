/**
 * 健康锁屏状态镜像：后端下发的会话数据 + 本窗口的播放偏好。
 *
 * 计时、完成层、退出提示都由后端决定；音量、静音、白噪音、任务面板开合、视频进度
 * 是纯本地状态，只影响这一扇窗口，不进共享数据。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { LockSessionView, PlayerView, SessionView } from '../api/types';
import { registerViewSink } from './viewSink';

/**
 * 把会话里的锁屏数据合并成本窗口的播放器视图。
 *
 * @param lock 后端下发的锁屏数据；`null` 表示当前没有锁屏。
 * @param previous 上一次的视图，用于保留本地播放偏好。
 * @returns 播放器视图；没有锁屏时为关闭态。
 */
function mergeLock(lock: LockSessionView | null, previous: PlayerView | null): PlayerView {
  const base = previous ?? {
    muted: false,
    volume: lock?.volume ?? 60,
    whiteNoise: false,
    tasksOpen: true,
    videoIndex: 0,
    videoPlaying: true,
    videoElapsed: 0,
  };
  if (!lock) {
    return {
      open: false,
      preview: false,
      mode: 'video',
      kicker: '',
      when: '',
      title: '',
      body: '',
      img: '',
      bg: '',
      alt: '',
      mediaTitle: '',
      durationSec: 0,
      elapsedSec: 0,
      playing: false,
      muted: base.muted,
      volume: base.volume,
      whiteNoise: false,
      stageFullscreen: false,
      tasksOpen: base.tasksOpen,
      complete: false,
      completeTitle: '',
      completeText: '',
      autoCloseLeft: 0,
      exitHint: '',
      exitButtonText: '',
      videos: [],
      videoIndex: 0,
      videoPlaying: false,
      videoDuration: 0,
      videoElapsed: 0,
      videoHasFile: false,
      exitMethod: 'button',
      cueStart: true,
      cueEnd: true,
      cueVolume: 60,
    };
  }
  // 新开一次锁屏时用后端带出的音量初始化，视频从头播放；同一锁屏的后续事件保留本地偏好。
  const isNewLock = previous === null || !previous.open;
  const isVideo = lock.mode === 'video';
  const local = isNewLock
    ? {
        muted: false,
        volume: lock.volume,
        whiteNoise: base.whiteNoise,
        tasksOpen: base.tasksOpen,
        videoIndex: isVideo ? 0 : base.videoIndex,
        videoPlaying: isVideo ? true : base.videoPlaying,
        videoElapsed: isVideo ? 0 : base.videoElapsed,
      }
    : base;
  return {
    open: true,
    ...lock,
    muted: local.muted,
    volume: local.volume,
    whiteNoise: local.whiteNoise,
    tasksOpen: local.tasksOpen,
    videoIndex: local.videoIndex,
    videoPlaying: local.videoPlaying,
    videoElapsed: local.videoElapsed,
  };
}

export const usePlayerStore = defineStore('player', () => {
  /** 播放器视图；`null` 表示尚未加载。 */
  const state = ref<PlayerView | null>(null);

  /**
   * 直接用一份播放器视图替换（本地交互命令的返回值走这里）。
   *
   * @param view 新的播放器视图。
   */
  function setView(view: unknown): void {
    if (view && typeof view === 'object' && 'open' in view) {
      state.value = view as PlayerView;
    }
  }

  /** 本地交互视图接收器：`video://changed` 之外的本地命令用它。 */
  registerViewSink('player', setView);

  /**
   * 用会话里的锁屏数据刷新本窗口。
   *
   * @param session 会话视图。
   */
  function applySession(session: SessionView): void {
    state.value = mergeLock(session.lock, state.value);
  }

  /** 拉取一次会话快照并合并。 */
  async function load(): Promise<void> {
    const session = await callCommand<SessionView | null>('session_get');
    if (session && typeof session === 'object' && session.kind) {
      applySession(session);
    }
  }

  /**
   * 执行一条本地播放器命令（轮播、进度、音量、任务面板）。
   *
   * @param name 命令 id，取值为 `player` 分组里保留的那些。
   * @param args 命令入参。
   * @returns 命令原始返回值。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    if (result && typeof result === 'object' && 'open' in result) {
      state.value = { ...(result as PlayerView) };
    }
    return result as T;
  }

  /**
   * 订阅会话变更：锁屏数据从这里进来。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<SessionView>(EVENT_NAMES.sessionChanged, applySession);
  }

  return { state, setView, applySession, load, dispatch, onEvent };
});
