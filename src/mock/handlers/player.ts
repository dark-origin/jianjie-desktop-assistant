/**
 * 08 健康锁屏的命令处理。
 *
 * 计时推进、视频轮播、舞台全屏、任务面板与完成层都在这里算好并写进 `state.player`；
 * 界面只渲染视图、发命令。休息计时每 200 毫秒由模块内的定时器推进，
 * 关闭后停止推进（定时器保持空转，解锁时不再累计）。
 */
import { COMPLETE_AUTO_CLOSE_SEC, MAX_QUICK_TASK_LEN, PREVIEW_IMAGE_SEC, PREVIEW_LOCK_SEC } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { AppConfig, Id, LibraryItem, PlayerView, Reminder, TodayView, ToastItem } from '../../api/types';
import type { Ctx } from '../context';
import { emit } from '../emitter';
import { playCue, setNoiseVolume, startWhiteNoise, stopWhiteNoise } from '../media';
import { add, remove, toggle } from '../ops/task-ops';
import { buildTodayView } from '../ops/today-view';
import { notifyShell, pauseAll, pickContent, resumeAll } from '../scheduler';
import { createInitialPlayer } from '../seed';
import { state } from '../state';

/** 计时推进步长（秒）：200 毫秒走 0.2 秒。 */
const TICK_STEP = 0.2;

/** 完成层自动关闭的累计器（秒），不足一秒时不减少视图里的整数。 */
let autoAccum = 0;

/** 上一次 tick 的时间戳，用真实间隔推进，页面被浏览器节流时不会走慢。 */
let lastTick = Date.now();

/** 模块内提示条自增序号，避免同一毫秒内 id 重复。 */
let toastSeq = 0;

/** 清零计时累计器与提示条序号，供 `window.__jjMock.seed()` 复位播放器运行时状态。 */
export function resetPlayerRuntime(): void {
  autoAccum = 0;
  lastTick = Date.now();
  toastSeq = 0;
}

/** 把秒数格式化成 `mm:ss`，四舍五入与原型 `fmt()` 一致。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  const mm = String(Math.floor(safe / 60)).padStart(2, '0');
  const ss = String(safe % 60).padStart(2, '0');
  return `${mm}:${ss}`;
}

/** 把数字夹到指定区间。 */
function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** 追加一条提示条并广播，供定时器与命令共用。 */
function pushToast(title: string, body: string, kind: ToastItem['kind'] = 'ok'): void {
  toastSeq += 1;
  const item: ToastItem = {
    id: `pt${Date.now().toString(36)}${toastSeq}`,
    kind,
    title,
    body,
    sticky: false,
    actionLabel: null,
  };
  state.toasts.push(item);
  emit(EVENT_NAMES.toastPush, item);
}

/** 按退出方式生成底部提示文案，与原型 `openPlayer()` 一致。 */
function exitHintText(config: AppConfig): string {
  const hints: Record<AppConfig['exitMethod'], string> = {
    button: '点击右上角「退出」返回工作现场',
    esc: '按 ESC 退出',
    click: '单击空白处退出',
    doubleClick: '双击空白处退出',
    hotkey: `按 ${config.lockHotkey.join(' + ')} 退出`,
  };
  return hints[config.exitMethod];
}

/** 视频列表把当前视频放到首位，与原型轮播顺序一致。 */
function orderVideos(videos: LibraryItem[], featured: LibraryItem | null): LibraryItem[] {
  if (!featured) {
    return [...videos];
  }
  return [featured, ...videos.filter((item) => item.id !== featured.id)];
}

/**
 * 切换当前视频：从头播放，并把「是否有真实文件」与全屏状态对齐。
 *
 * 切到不带文件的内容时先退出舞台全屏，与原型 `bindStageVideo()` 一致。
 *
 * @param index 视频列表下标
 */
function selectVideo(index: number): void {
  const view = state.player;
  const item = view.videos[index];
  if (!item) {
    return;
  }
  if (view.stageFullscreen && !item.src) {
    view.stageFullscreen = false;
    resumeAll('stage');
  }
  view.videoIndex = index;
  view.videoElapsed = 0;
  view.videoPlaying = true;
  view.videoDuration = item.duration;
  view.videoHasFile = Boolean(item.src);
}

/** 关掉白噪音与舞台全屏，回到播放器关闭状态。 */
function resetPlayer(): void {
  stopWhiteNoise();
  if (state.player.stageFullscreen) {
    resumeAll('stage');
  }
  const closed = createInitialPlayer(state.player.volume);
  closed.tasksOpen = state.player.tasksOpen;
  state.player = closed;
}

/** 广播播放器与外壳视图；每次发新对象，Vue 才能感知同一实例内的字段变化。 */
function publish(): void {
  emit(EVENT_NAMES.playerChanged, { ...state.player });
  notifyShell();
}

/**
 * 进入完成层：正式休息开始 15 秒自动关闭，预览层不自动关闭。
 *
 * @param preview 是否为预览模式
 */
function enterComplete(preview: boolean): void {
  const view = state.player;
  if (!view.open || view.complete) {
    return;
  }
  if (view.stageFullscreen) {
    view.stageFullscreen = false;
    resumeAll('stage');
  }
  stopWhiteNoise();
  view.whiteNoise = false;
  view.complete = true;
  view.playing = false;
  view.videoPlaying = false;
  view.completeTitle = preview ? '预览结束' : '休息完成';
  view.completeText = preview
    ? '这是一次预览，未计入休息时长。'
    : `已休息 ${fmt(view.elapsedSec)}，工作现场已恢复。`;
  view.autoCloseLeft = preview ? 0 : COMPLETE_AUTO_CLOSE_SEC;
  autoAccum = 0;
  if (state.configApplied.cueEnd) {
    playCue('end');
  }
}

/**
 * 关闭锁屏：停掉白噪音、退出全屏，并按需补「休息结束」提示条。
 *
 * @param auto 是否由完成层的自动关闭触发
 */
function closePlayer(auto: boolean): void {
  if (!state.player.open) {
    return;
  }
  if (!state.player.complete && state.configApplied.cueEnd) {
    playCue('end');
  }
  resetPlayer();
  publish();
  if (auto) {
    pushToast('休息结束', '已恢复到进入锁屏前的工作现场。');
  }
}

/**
 * 组装一份新的播放器视图。
 *
 * @param source 视图来源：提醒、内容库条目或直接指定
 * @param preview 是否预览
 * @param videoId 指定视频 id
 * @returns 已填好的播放器视图
 */
function buildPlayer(
  source: { reminder?: Reminder; item?: LibraryItem },
  preview: boolean,
  videoId?: string,
): PlayerView {
  const config = state.configApplied;
  const videos = state.library.items.filter((item) => item.type === 'video');
  const base = createInitialPlayer(config.volume);

  if (source.item) {
    const item = source.item;
    const isVideo = item.type === 'video';
    const featured = isVideo ? videos.find((video) => video.id === item.id) ?? item : null;
    return {
      ...base,
      open: true,
      preview,
      mode: isVideo ? 'video' : 'image',
      kicker: isVideo ? '内容管理试播' : '背景图试播',
      when: isVideo ? `视频 · ${fmt(item.duration)}` : '背景图',
      title: item.title,
      body: isVideo ? item.tip : '这张图会作为锁屏背后的整屏底图。',
      img: isVideo ? item.cover : item.src,
      bg: isVideo ? '' : item.src,
      alt: item.alt,
      mediaTitle: item.title,
      durationSec: preview ? (isVideo ? PREVIEW_LOCK_SEC : PREVIEW_IMAGE_SEC) : (isVideo ? item.duration : 60),
      playing: true,
      muted: config.volume === 0,
      exitHint: preview ? '预览态可随时按 ESC 退出，不计入休息时长' : exitHintText(config),
      exitButtonText: preview ? '退出预览' : '退出',
      videos: featured ? orderVideos(videos, featured) : [],
      videoPlaying: Boolean(featured),
      videoDuration: featured?.duration ?? 0,
      videoHasFile: Boolean(featured?.src),
    };
  }

  const reminder = source.reminder ?? state.reminders.find((item) => item.id === 'r1') ?? state.reminders[0];
  const picked = pickContent(reminder);
  const featured = videoId
    ? videos.find((video) => video.id === videoId) ?? picked.video
    : picked.video;
  const mode = featured ? 'video' : 'image';
  const writing = String(reminder?.body || '');
  const fallbackBody = mode === 'image'
    ? '把视线从屏幕移开，慢慢呼吸。'
    : (featured?.tip || '跟着视频慢慢活动，把呼吸放慢。');
  const body = writing.includes('{remaining}') ? fallbackBody : writing || fallbackBody;
  const durationSec = preview
    ? (mode === 'image' ? PREVIEW_IMAGE_SEC : PREVIEW_LOCK_SEC)
    : Math.max(1, config.duration) * 60;

  return {
    ...base,
    open: true,
    preview,
    mode,
    kicker: reminder?.name ?? '',
    when: mode === 'image' ? '背景图 · 整屏铺满' : `视频 · ${fmt(featured?.duration ?? 0)}`,
    title: reminder?.title ?? '',
    body,
    img: mode === 'image' ? (picked.bg?.src ?? '/assets/stock/plant.jpg') : (featured?.cover || picked.bg?.src || ''),
    bg: picked.bg?.src ?? '',
    alt: mode === 'image' ? (picked.bg?.alt ?? '') : (featured?.alt ?? ''),
    mediaTitle: mode === 'image' ? (picked.bg?.title ?? '') : (featured?.title ?? ''),
    durationSec,
    playing: true,
    muted: config.volume === 0,
    exitHint: preview ? '预览态可随时按 ESC 退出，不计入休息时长' : exitHintText(config),
    exitButtonText: preview ? '退出预览' : '退出',
    videos: mode === 'video' ? orderVideos(videos, featured) : [],
    videoPlaying: mode === 'video',
    videoDuration: featured?.duration ?? 0,
    videoHasFile: Boolean(featured?.src),
  };
}

/** 计时与视频推进、完成层自动关闭；每 200 毫秒执行一次。 */
function advance(): void {
  const now = Date.now();
  const delta = Math.min(1, Math.max(0, (now - lastTick) / 1000));
  lastTick = now;
  const view = state.player;
  if (!view.open) {
    return;
  }
  if (view.complete) {
    if (view.preview || view.autoCloseLeft <= 0) {
      return;
    }
    autoAccum += delta;
    if (autoAccum < 1) {
      return;
    }
    autoAccum -= 1;
    view.autoCloseLeft = Math.max(0, view.autoCloseLeft - 1);
    if (view.autoCloseLeft === 0) {
      closePlayer(true);
      return;
    }
    emit(EVENT_NAMES.playerChanged, { ...view });
    return;
  }

  if (view.playing) {
    view.elapsedSec = Math.min(view.durationSec, view.elapsedSec + delta);
  }
  if (view.videoPlaying) {
    const next = view.videoElapsed + delta;
    if (next >= view.videoDuration) {
      if (view.videoHasFile) {
        view.videoElapsed = 0;
      } else {
        view.videoElapsed = view.videoDuration;
        view.videoPlaying = false;
      }
    } else {
      view.videoElapsed = next;
    }
  }
  if (view.playing && view.elapsedSec >= view.durationSec) {
    enterComplete(view.preview);
  }
  emit(EVENT_NAMES.playerChanged, { ...view });
}

/** 定时器句柄挂到 window，避免 Vite 热更新时重复创建。 */
const host = window as Window & { __jjPlayerTicker?: number };
if (!host.__jjPlayerTicker) {
  host.__jjPlayerTicker = setInterval(advance, TICK_STEP * 1000);
}

/** 任务面板命令的统一返回：附带今日视图，让今日窗口同步刷新。 */
function withToday(): PlayerView & { also: { today: TodayView } } {
  const today = buildTodayView(state);
  emit(EVENT_NAMES.todayChanged, today);
  return { ...state.player, also: { today } };
}

/** 把「秒」或「百分比」换算成目标秒数。 */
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

/** 08 全部命令的实现表。 */
export default {
  'player.get': (): PlayerView => state.player,

  'player-start': (args: Record<string, unknown>): PlayerView => {
    const preview = Boolean(args.preview);
    const itemId = typeof args.itemId === 'string' ? args.itemId : '';
    const reminderId = typeof args.reminderId === 'string' ? args.reminderId : '';
    const videoId = typeof args.videoId === 'string' ? args.videoId : '';
    const item = itemId ? state.library.items.find((entry) => entry.id === itemId) : undefined;
    const reminder = !item && reminderId
      ? state.reminders.find((entry) => entry.id === reminderId)
      : undefined;

    state.player = buildPlayer({ item, reminder }, preview, videoId || undefined);
    if (state.configApplied.cueStart) {
      playCue('start');
    }
    publish();
    return state.player;
  },

  'lock-preview': (): PlayerView => {
    state.player = buildPlayer({ reminder: state.reminders[0] }, true);
    if (state.configApplied.cueStart) {
      playCue('start');
    }
    publish();
    return state.player;
  },

  'p-tasks-toggle': (): PlayerView => {
    state.player.tasksOpen = !state.player.tasksOpen;
    publish();
    return state.player;
  },

  'p-task-toggle': (args: Record<string, unknown>): PlayerView & { also: { today: TodayView } } => {
    const id = String(args.id ?? '');
    state.today.items = toggle(state.today.items, id) as typeof state.today.items;
    publish();
    return withToday();
  },

  'p-task-add': (args: Record<string, unknown>): PlayerView & { also: { today: TodayView } } => {
    const title = String(args.title ?? '').trim().slice(0, MAX_QUICK_TASK_LEN);
    if (title) {
      state.today.items = add(state.today.items, title) as typeof state.today.items;
    }
    publish();
    return withToday();
  },

  'p-task-del': (args: Record<string, unknown>): PlayerView & { also: { today: TodayView } } => {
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
      pushToast('已删除', title + (extra > 0 ? ` 及 ${extra} 个子任务` : ''), 'warn');
    }
    publish();
    return withToday();
  },

  'carousel-go': (args: Record<string, unknown>): PlayerView => {
    const index = Number(args.index);
    if (Number.isInteger(index) && state.player.videos[index]) {
      selectVideo(index);
    }
    publish();
    return state.player;
  },

  'p-toggle': (): PlayerView => {
    const view = state.player;
    view.videoPlaying = !view.videoPlaying;
    if (view.videoPlaying && view.videoElapsed >= view.videoDuration) {
      view.videoElapsed = 0;
    }
    publish();
    return view;
  },

  'p-seek': (args: Record<string, unknown>): PlayerView => {
    const view = state.player;
    view.videoElapsed = targetSeconds(args, view.videoDuration);
    publish();
    return view;
  },

  'p-full': (_args: Record<string, unknown>, ctx: Ctx): PlayerView => {
    const view = state.player;
    if (!view.videoHasFile) {
      ctx.toast({ kind: 'warn', title: '当前不是视频画面', body: '切换到视频后即可全屏播放。' });
      return view;
    }
    view.stageFullscreen = !view.stageFullscreen;
    if (view.stageFullscreen) {
      const changed = pauseAll('stage');
      if (changed) {
        ctx.toast({
          title: '已暂停全部提醒',
          body: '全屏播放期间弹窗与锁屏不会打断，退出全屏后自动恢复。',
        });
      }
    } else {
      resumeAll('stage');
    }
    publish();
    return view;
  },

  'video-list': (): PlayerView => state.player,

  'video-picker-close': (): PlayerView => state.player,

  'video-picker-random': (): PlayerView => {
    const view = state.player;
    if (view.videos.length > 1) {
      let index = Math.floor(Math.random() * view.videos.length);
      if (index === view.videoIndex) {
        index = (index + 1) % view.videos.length;
      }
      selectVideo(index);
    } else if (view.videos.length === 1) {
      selectVideo(0);
    }
    publish();
    return view;
  },

  'video-picker-pick': (args: Record<string, unknown>): PlayerView => {
    const index = Number(args.index);
    if (Number.isInteger(index)) {
      selectVideo(index);
    }
    publish();
    return state.player;
  },

  'player-toggle': (): PlayerView => {
    state.player.playing = !state.player.playing;
    publish();
    return state.player;
  },

  'player-mute': (): PlayerView => {
    const view = state.player;
    view.muted = !view.muted;
    setNoiseVolume(view.muted ? 0 : view.volume);
    publish();
    return view;
  },

  'player-volume': (args: Record<string, unknown>): PlayerView => {
    const view = state.player;
    const volume = typeof args.volume === 'number' ? args.volume : view.volume;
    view.volume = Math.round(clamp(volume, 0, 100));
    view.muted = view.volume === 0;
    setNoiseVolume(view.muted ? 0 : view.volume);
    publish();
    return view;
  },

  'player-seek': (args: Record<string, unknown>): PlayerView => {
    const view = state.player;
    view.elapsedSec = targetSeconds(args, view.durationSec);
    if (view.elapsedSec >= view.durationSec) {
      enterComplete(view.preview);
    }
    publish();
    return view;
  },

  'player-sound': (): PlayerView => {
    const view = state.player;
    view.whiteNoise = !view.whiteNoise;
    if (view.whiteNoise) {
      setNoiseVolume(view.muted ? 0 : view.volume);
      startWhiteNoise();
    } else {
      stopWhiteNoise();
    }
    publish();
    return view;
  },

  'player-exit': (): PlayerView => {
    closePlayer(false);
    return state.player;
  },

  'player-complete': (): PlayerView => {
    enterComplete(state.player.preview);
    publish();
    return state.player;
  },
};
