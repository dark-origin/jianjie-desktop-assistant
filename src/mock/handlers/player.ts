/**
 * @file 08 健康锁屏窗口内的本地交互命令。
 *
 * 休息计时、会话开关、完成层与舞台全屏都由 Rust 会话状态机负责，本模块只在
 * `session://changed` 到达时把锁屏数据合并成一份本地视图，再处理视频轮播、任务面板、
 * 音量与白噪音这些不改共享域的窗口内操作。
 */

import { MAX_QUICK_TASK_LEN } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { Id, NoiseItem, NoiseView, PlayerView, SessionView, TodayView } from '../../api/types';
import type { Ctx } from '../context';
import { emit, on } from '../emitter';
import { playNoiseItem, setNoiseVolume, stopNoisePlayer } from '../media';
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

/** 最近一次会话载荷：噪声目标由它的锁屏/卡片字段推导。 */
let sessionData: SessionView | null = null;

/** 可选白噪音与默认项，随会话事件刷新；首屏用种子数据兜底。 */
let noiseItems: NoiseItem[] = [...state.noise.items];

/** 默认白噪音 id。 */
let noiseDefaultId = state.noise.defaultId;

/** 本窗口当前选择的白噪音 id，空串表示关闭。 */
let noiseId = '';

/** 用户本次会话的手动选择：`undefined` 未手动改过，`null` 手动关闭，字符串为选中的 id。 */
let manualNoiseId: string | null | undefined;

/** 正在播放的噪声 id；`null` 表示当前没有声音在响。 */
let playingNoiseId: string | null = null;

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
 * 把提醒里的 `default` 换成当前默认噪声 id。
 *
 * @param id 提醒里保存的噪声 id
 * @returns 可直接播放的噪声 id
 */
function resolveNoiseId(id: string): string {
  return id === 'default' ? noiseDefaultId : id;
}

/**
 * 把 id 解析成可播放的条目：找不到时回落到默认项，默认项也找不到时回落到第一条。
 *
 * 提醒里保存的声源可能已被删除，这里统一收敛，避免调用方各自兜底。
 *
 * @param id 目标噪声 id
 * @returns 可播放条目；库为空时为 `null`
 */
function pickNoiseItem(id: string): NoiseItem | null {
  const direct = noiseItems.find((entry) => entry.id === id);
  if (direct) {
    return direct;
  }
  const fallbackDefault = noiseItems.find((entry) => entry.id === noiseDefaultId);
  if (fallbackDefault) {
    return fallbackDefault;
  }
  return noiseItems[0] ?? null;
}

/**
 * 判断事件载荷是否为白噪音视图：带 `items` 数组与 `defaultId` 字符串即可。
 *
 * @param value 事件载荷
 * @returns 是白噪音视图时为 `true`
 */
function isNoiseView(value: unknown): value is NoiseView {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const candidate = value as { items?: unknown; defaultId?: unknown };
  return Array.isArray(candidate.items) && typeof candidate.defaultId === 'string';
}

/**
 * 会话期望的噪声 id：锁屏优先，其次卡片；都没开时为 `null`。
 *
 * @returns 期望播放的噪声 id，或 `null` 表示应当静音
 */
function wantedNoiseId(): string | null {
  if (manualNoiseId !== undefined) {
    return manualNoiseId;
  }
  const lock = sessionData?.lock;
  if (lock) {
    // 锁屏视频与白噪音二选一：视频模式视频优先，不自动开噪声。
    if (lock.mode === 'video') {
      return null;
    }
    return lock.noiseEnabled ? resolveNoiseId(lock.noiseId) : null;
  }
  if (sessionData?.card?.noiseEnabled) {
    return resolveNoiseId(sessionData.card.noiseId);
  }
  return null;
}

/**
 * 判断当前 WebView 是否负责播放这次会话的噪声。
 *
 * 所有窗口都会加载 player handler 并收到会话事件，只有与形态匹配的窗口出声，
 * 联调台（没有窗口标识）不分窗口。
 *
 * @returns 本窗口负责播放时为 `true`
 */
function ownsSessionNoise(): boolean {
  const label = document.body.dataset.win ?? '';
  const kind = sessionData?.kind ?? 'none';
  return label === '' || label === kind;
}

/**
 * 让实际播放的噪声与期望目标保持一致。
 *
 * 目标没变就不打断当前音频：预提醒进入正式锁屏时同一声源继续播。
 */
function syncNoise(): void {
  if (!view) {
    return;
  }
  const wanted = ownsSessionNoise() ? wantedNoiseId() : null;
  const target = wanted === null ? null : pickNoiseItem(wanted);
  const targetId = target?.id ?? '';
  if (targetId === (playingNoiseId ?? '') && view.noiseId === targetId && view.whiteNoise === (target !== null)) {
    return;
  }
  if (target === null) {
    playingNoiseId = null;
    stopNoisePlayer();
    view.whiteNoise = false;
    view.noiseId = '';
    publish();
    return;
  }
  if (target.id !== playingNoiseId) {
    playNoiseItem(target, view.muted ? 0 : view.volume);
  }
  playingNoiseId = target.id;
  noiseId = target.id;
  view.noiseId = target.id;
  view.whiteNoise = true;
  publish();
}

/**
 * 直接播放指定噪声，并把它记成当前选择。
 *
 * @param id 噪声 id
 * @param value 本地播放器视图
 * @returns 找到并开始播放时为 `true`，id 不存在时为 `false`
 */
function startNoise(id: string, value: PlayerView): boolean {
  const item = noiseItems.find((entry) => entry.id === id);
  if (!item) {
    return false;
  }
  noiseId = item.id;
  playingNoiseId = item.id;
  value.noiseId = item.id;
  value.whiteNoise = true;
  playNoiseItem(item, value.muted ? 0 : value.volume);
  return true;
}

/**
 * 停掉白噪音并清空手动选择，供视频开始播放时保证两路声音不同时存在。
 */
function muteNoiseForVideo(): void {
  playingNoiseId = null;
  manualNoiseId = undefined;
  stopNoisePlayer();
  if (view) {
    view.whiteNoise = false;
    publish();
  }
}

/**
 * 把会话数据合并进本地视图，本地字段保持上一次的取值。
 *
 * 白噪音列表与默认项取会话下发的值；锁屏打开时若本地还没选过，就沿用提醒里
 * 保存的声源，用户手动改过的选择优先。
 *
 * @param session 会话视图；锁屏为 `null` 表示会话已结束，回到关闭态
 * @returns 合并后的播放器视图
 */
function mergeLock(session: SessionView): PlayerView {
  const { lock } = session;
  noiseItems = [...session.noises];
  noiseDefaultId = session.noiseDefaultId;
  if (session.kind === 'none') {
    manualNoiseId = undefined;
    noiseId = '';
    playingNoiseId = null;
    stopNoisePlayer();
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
      noiseItems: [...noiseItems],
      noiseDefaultId,
      noiseId: '',
    };
  }
  if (!lock) {
    // 卡片会话：锁屏没开，噪声仍按卡片的开关走，本地选择保留。
    const closed = view ?? createInitialPlayer(state.configApplied.volume);
    return {
      ...closed,
      open: false,
      preview: false,
      playing: false,
      videoPlaying: false,
      stageFullscreen: false,
      whiteNoise: playingNoiseId !== null,
      complete: false,
      noiseItems: [...noiseItems],
      noiseDefaultId,
      noiseId,
    };
  }
  const previous = view && view.open ? view : null;
  const local = previous ?? createInitialPlayer(lock.volume);
  // 新开一屏视频锁屏时视频默认在播，和原型一致；只在新开时置一次，避免每秒
  // 会话事件把用户手动的暂停冲掉。
  if (!previous && lock.mode === 'video' && lock.videos.length > 0) {
    local.videoPlaying = true;
  }
  if (!noiseId && lock.noiseEnabled) {
    noiseId = resolveNoiseId(lock.noiseId);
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
    whiteNoise: playingNoiseId !== null,
    noiseItems: [...noiseItems],
    noiseDefaultId,
    noiseId,
  };
}

/** 会话变化时重算本地视图与噪声，并广播给锁屏窗口。 */
on(EVENT_NAMES.sessionChanged, (payload) => {
  if (!isSessionView(payload)) {
    return;
  }
  sessionData = payload;
  view = mergeLock(payload);
  syncNoise();
  emit(EVENT_NAMES.playerChanged, { ...view });
});

/**
 * 设置中心改动白噪音库时刷新本地列表与默认项。
 *
 * 正在播放的条目可能在别处被删除或改默认，这里重算一次播放目标，让锁屏与
 * 设置中心保持一致。
 */
on(EVENT_NAMES.noiseChanged, (payload) => {
  if (!isNoiseView(payload)) {
    return;
  }
  noiseItems = [...payload.items];
  noiseDefaultId = payload.defaultId;
  const current = ensure();
  current.noiseItems = [...noiseItems];
  current.noiseDefaultId = noiseDefaultId;
  syncNoise();
  publish();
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
  muteNoiseForVideo();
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
    if (current.videoPlaying) {
      muteNoiseForVideo();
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
    if (current.whiteNoise) {
      manualNoiseId = null;
      noiseId = '';
      playingNoiseId = null;
      stopNoisePlayer();
      current.whiteNoise = false;
      current.noiseId = '';
    } else {
      // 先按会话设置开；会话没指定声源时播放当前选择或默认项。
      manualNoiseId = undefined;
      syncNoise();
      if (!current.whiteNoise) {
        const fallback = noiseId || noiseDefaultId;
        if (startNoise(fallback, current)) {
          manualNoiseId = fallback;
        }
      }
      if (current.whiteNoise) {
        current.videoPlaying = false;
      }
    }
    publish();
    return current;
  },

  'player-noise-pick': (args: Record<string, unknown>): PlayerView => {
    const current = ensure();
    const id = String(args.id ?? '');
    if (!id) {
      manualNoiseId = null;
      noiseId = '';
      playingNoiseId = null;
      stopNoisePlayer();
      current.noiseId = '';
      current.whiteNoise = false;
    } else if (current.open && startNoise(id, current)) {
      manualNoiseId = id;
      current.videoPlaying = false;
    } else {
      // 锁屏没开时只记下选择，等会话开始时再播。
      const item = noiseItems.find((entry) => entry.id === id);
      if (item) {
        manualNoiseId = item.id;
        noiseId = item.id;
        current.noiseId = item.id;
      }
    }
    publish();
    return current;
  },
};
