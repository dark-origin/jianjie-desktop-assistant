/**
 * @file 08 健康锁屏窗口内的本地交互命令。
 *
 * 休息计时、会话开关、完成层与舞台全屏都由 Rust 会话状态机负责，本模块只在
 * `session://changed` 到达时把锁屏数据合并成一份本地视图，再处理视频轮播、任务面板、
 * 音量与白噪音这些不改共享域的窗口内操作。
 */

import { MAX_QUICK_TASK_LEN } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { Id, LockSessionView, PlayerView, SessionView, TodayView } from '../../api/types';
import type { Ctx } from '../context';
import { emit, on } from '../emitter';
import { setNoiseVolume, startWhiteNoise, stopWhiteNoise } from '../media';
import { add, remove, toggle } from '../ops/task-ops';
import { buildTodayView } from '../ops/today-view';
import { createInitialPlayer } from '../seed';
import { state } from '../state';

/**
 * 上一份会话锁屏数据合并本地字段后的完整视图；`null` 表示还没收到会话事件。
 *
 * 视频索引、视频进度、音量、静音、白噪音与任务面板开合留在本地，会话事件不会覆盖。
 */
let view: PlayerView | null = null;

/**
 * 判断会话事件载荷是否可用：只要有 `lock` 字段就按会话视图处理。
 *
 * @param value 事件的原始载荷
 * @returns 是否可当作会话视图读取
 */
function isSessionView(value: unknown): value is SessionView {
  return typeof value === 'object' && value !== null && 'lock' in value;
}

/**
 * 把会话的锁屏数据合并进本地视图，本地字段保持上一次的取值。
 *
 * @param lock 锁屏数据；`null` 表示会话已结束，回到关闭态
 * @returns 合并后的播放器视图
 */
function mergeLock(lock: LockSessionView | null): PlayerView {
  if (!lock) {
    if (view?.whiteNoise) {
      stopWhiteNoise();
    }
    const closed = view ?? createInitialPlayer(state.configApplied.volume);
    return {
      ...closed,
      open: false,
      preview: false,
      playing: false,
      videoPlaying: false,
      stageFullscreen: false,
      whiteNoise: false,
      complete: false,
    };
  }
  const previous = view && view.open ? view : null;
  const local = previous ?? createInitialPlayer(lock.volume);
  // 新开一屏视频锁屏时视频默认在播，和原型一致；只在新开时置一次，避免每秒
  // 会话事件把用户手动的暂停冲掉。
  if (!previous && lock.mode === 'video' && lock.videos.length > 0) {
    local.videoPlaying = true;
  }
  return {
    ...local,
    open: true,
    preview: lock.preview,
    mode: lock.mode,
    kicker: lock.kicker,
    when: lock.when,
    title: lock.title,
    body: lock.body,
    img: lock.img,
    bg: lock.bg,
    alt: lock.alt,
    mediaTitle: lock.mediaTitle,
    durationSec: lock.durationSec,
    elapsedSec: lock.elapsedSec,
    playing: lock.playing,
    stageFullscreen: lock.stageFullscreen,
    complete: lock.complete,
    completeTitle: lock.completeTitle,
    completeText: lock.completeText,
    autoCloseLeft: lock.autoCloseLeft,
    exitHint: lock.exitHint,
    exitButtonText: lock.exitButtonText,
    videos: lock.videos,
    videoDuration: lock.videoDuration,
    videoHasFile: lock.videoHasFile,
    volume: previous ? previous.volume : lock.volume,
    muted: previous ? previous.muted : lock.volume === 0,
  };
}

/** 会话变化时重算本地视图并广播，锁屏窗口据此刷新。 */
on(EVENT_NAMES.sessionChanged, (payload) => {
  if (!isSessionView(payload)) {
    return;
  }
  view = mergeLock(payload.lock);
  emit(EVENT_NAMES.playerChanged, { ...view });
});

/** 取当前视图；从未收到会话事件时用关闭态兜底。 */
function ensure(): PlayerView {
  if (!view) {
    view = createInitialPlayer(state.configApplied.volume);
  }
  return view;
}

/** 广播播放器视图；每次发新对象，Vue 才能感知同一实例内的字段变化。 */
function publish(): void {
  emit(EVENT_NAMES.playerChanged, { ...ensure() });
}

/** 把数字夹到指定区间。 */
function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/**
 * 切换当前视频：从头播放，并把时长与「是否有真实文件」对齐到新条目。
 *
 * @param index 视频列表下标
 * @returns 是否切换成功
 */
function selectVideo(index: number): boolean {
  const current = ensure();
  const item = current.videos[index];
  if (!item) {
    return false;
  }
  current.videoIndex = index;
  current.videoElapsed = 0;
  current.videoPlaying = true;
  current.videoDuration = item.duration;
  current.videoHasFile = Boolean(item.src);
  return true;
}

/**
 * 把「秒」或「百分比」换算成目标秒数。
 *
 * @param args 命令参数，支持 `seconds` 与 `percent`
 * @param duration 总时长，秒
 * @returns 夹在 0 到总时长之间的秒数
 */
function targetSeconds(args: Record<string, unknown>, duration: number): number {
  if (typeof args.seconds === 'number') {
    return clamp(args.seconds, 0, duration);
  }
  const percent = typeof args.percent === 'number' ? args.percent : 0;
  if (percent >= 99.5) {
    return duration;
  }
  return clamp((duration * percent) / 100, 0, duration);
}

/**
 * 任务面板命令的统一返回：附带今日视图，让今日窗口同步刷新。
 *
 * @returns 播放器视图与今日视图
 */
function withToday(): PlayerView & { also: { today: TodayView } } {
  const today = buildTodayView(state);
  emit(EVENT_NAMES.todayChanged, today);
  return { ...ensure(), also: { today } };
}

/** 08 的窗口内交互命令实现表。 */
export default {
  'player.get': (): PlayerView => view ?? createInitialPlayer(state.configApplied.volume),

  'p-tasks-toggle': (): PlayerView => {
    const current = ensure();
    current.tasksOpen = !current.tasksOpen;
    publish();
    return current;
  },

  'p-task-toggle': (args: Record<string, unknown>): PlayerView & { also: { today: TodayView } } => {
    const id = String(args.id ?? '');
    state.today.items = toggle(state.today.items, id) as typeof state.today.items;
    return withToday();
  },

  'p-task-add': (args: Record<string, unknown>): PlayerView & { also: { today: TodayView } } => {
    const title = String(args.title ?? '').trim().slice(0, MAX_QUICK_TASK_LEN);
    if (title) {
      state.today.items = add(state.today.items, title) as typeof state.today.items;
    }
    return withToday();
  },

  'p-task-del': (args: Record<string, unknown>, ctx: Ctx): PlayerView & { also: { today: TodayView } } => {
    const id: Id = String(args.id ?? '');
    const items = state.today.items;
    const index = items.findIndex((item) => item.id === id);
    if (index >= 0) {
      const level = items[index].level;
      let end = index + 1;
      while (end < items.length && items[end].level > level) {
        end += 1;
      }
      const title = items[index].title;
      const extra = end - index - 1;
      state.today.items = remove(items, id) as typeof state.today.items;
      ctx.toast({ kind: 'warn', title: '已删除', body: title + (extra > 0 ? ` 及 ${extra} 个子任务` : '') });
    }
    return withToday();
  },

  'carousel-go': (args: Record<string, unknown>): PlayerView => {
    const index = Number(args.index);
    if (Number.isInteger(index)) {
      selectVideo(index);
    }
    publish();
    return ensure();
  },

  'p-toggle': (): PlayerView => {
    const current = ensure();
    current.videoPlaying = !current.videoPlaying;
    if (current.videoPlaying && current.videoElapsed >= current.videoDuration) {
      current.videoElapsed = 0;
    }
    publish();
    return current;
  },

  'p-seek': (args: Record<string, unknown>): PlayerView => {
    const current = ensure();
    current.videoElapsed = targetSeconds(args, current.videoDuration);
    publish();
    return current;
  },

  'video-list': (): PlayerView => ensure(),

  'video-picker-close': (): PlayerView => ensure(),

  'video-picker-random': (): PlayerView => {
    const current = ensure();
    if (current.videos.length > 1) {
      let index = Math.floor(Math.random() * current.videos.length);
      if (index === current.videoIndex) {
        index = (index + 1) % current.videos.length;
      }
      selectVideo(index);
    } else if (current.videos.length === 1) {
      selectVideo(0);
    }
    publish();
    return ensure();
  },

  'video-picker-pick': (args: Record<string, unknown>): PlayerView => {
    const index = Number(args.index);
    if (Number.isInteger(index)) {
      selectVideo(index);
    }
    publish();
    return ensure();
  },

  'player-toggle': (): PlayerView => {
    const current = ensure();
    current.playing = !current.playing;
    publish();
    return current;
  },

  'player-mute': (): PlayerView => {
    const current = ensure();
    current.muted = !current.muted;
    setNoiseVolume(current.muted ? 0 : current.volume);
    publish();
    return current;
  },

  'player-volume': (args: Record<string, unknown>): PlayerView => {
    const current = ensure();
    const volume = typeof args.volume === 'number' ? args.volume : current.volume;
    current.volume = Math.round(clamp(volume, 0, 100));
    current.muted = current.volume === 0;
    setNoiseVolume(current.muted ? 0 : current.volume);
    publish();
    return current;
  },

  'player-seek': (args: Record<string, unknown>): PlayerView => {
    const current = ensure();
    current.elapsedSec = targetSeconds(args, current.durationSec);
    publish();
    return current;
  },

  'player-sound': (): PlayerView => {
    const current = ensure();
    current.whiteNoise = !current.whiteNoise;
    if (current.whiteNoise) {
      setNoiseVolume(current.muted ? 0 : current.volume);
      startWhiteNoise();
    } else {
      stopWhiteNoise();
    }
    publish();
    return current;
  },
};
