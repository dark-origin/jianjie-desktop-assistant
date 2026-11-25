/**
 * @file 07 提醒页面与提示条的命令处理器。
 *
 * 负责三件事：整屏提醒页（弹窗页 / 预提醒页）的打开与关闭、角落提醒卡上的用户动作、
 * 视频弹窗的播放控制；提示条的驻留计时也放在这里，因为提示条属于本模块。
 *
 * 角落卡本身由 06 调度产出（`scheduler://tick` 的载荷里带 `corner`），本文件只处理
 * 用户动作。视图拼装在 `ops/page-views.ts`，页面与视频弹窗的状态写在 `state.page`，
 * 每次改动后发 `page://changed`；涉及角落卡的动作统一走 `notifyFire()`。
 */
import { callCommand } from '../../api/commands';
import { EVENT_NAMES } from '../../api/events';
import type {
  CornerCardView,
  Id,
  PageSceneView,
  Reminder,
  ReminderKind,
  ToastItem,
  VideoModalView,
} from '../../api/types';
import { createCtx, type Ctx } from '../context';
import { registerDebugAction } from '../debug';
import { emit } from '../emitter';
import {
  buildPopupCard,
  buildPrelockCard,
  buildVideoModal,
  clamp,
  findVideo,
  patchVideo,
  resetCorner,
  resetPage,
  resetVideo,
} from '../ops/page-views';
import { dropToast, installToastExpiry } from '../ops/toast-queue';
import { cancelLock, notifyFire, notifyShell, snooze, startLockFor } from '../scheduler';
import { state } from '../state';

/** 视频弹窗的进度推进间隔（毫秒），与原型 250 毫秒一致。 */
const VIDEO_TICK_MS = 250;

/** 视频弹窗的进度计时器，关闭后置空。 */
let videoTimer: ReturnType<typeof setInterval> | undefined;

/** 把命令入参里的提醒 id 读成字符串。 */
function argId(args: Record<string, unknown>): Id {
  if (typeof args.reminderId === 'string') {
    return args.reminderId;
  }
  return typeof args.id === 'string' ? args.id : '';
}

/**
 * 找一条提醒：优先用入参 id 命中且类型一致的那条，否则回落到该类型的第一条。
 *
 * @param args 命令入参
 * @param kind 期望的提醒类型
 * @returns 命中的提醒，没有该类型的提醒时为 `null`
 */
function resolveReminder(args: Record<string, unknown>, kind: ReminderKind): Reminder | null {
  const id = argId(args);
  const byId = id ? state.reminders.find((item) => item.id === id) : undefined;
  if (byId && byId.kind === kind) {
    return byId;
  }
  return state.reminders.find((item) => item.kind === kind) ?? null;
}

/** 广播提醒页视图并返回它。 */
function publishPage(): PageSceneView {
  emit(EVENT_NAMES.pageChanged, state.page);
  return state.page;
}

/** 停掉视频弹窗的进度计时器。 */
function stopVideoTimer(): void {
  clearInterval(videoTimer);
  videoTimer = undefined;
}

/** 启动视频弹窗的进度计时器；已启动时直接返回。 */
function ensureVideoTimer(): void {
  if (videoTimer !== undefined) {
    return;
  }
  videoTimer = setInterval(() => {
    const video = state.page.video;
    if (!video.open) {
      stopVideoTimer();
      return;
    }
    if (!video.playing || video.durationSec <= 0) {
      return;
    }
    const elapsed = Math.min(video.durationSec, video.elapsedSec + VIDEO_TICK_MS / 1000);
    patchVideo({ elapsedSec: elapsed, playing: elapsed < video.durationSec });
    publishPage();
  }, VIDEO_TICK_MS);
}

/** 改视频弹窗状态、推进计时器并广播。 */
function updateVideo(patch: Partial<VideoModalView>): PageSceneView {
  patchVideo(patch);
  ensureVideoTimer();
  return publishPage();
}

/**
 * 打开视频弹窗；找不到视频时给一条提示并保持原状态。
 *
 * @param id 内容库里的视频 id
 */
function openVideo(id: Id): void {
  const item = findVideo(id);
  if (!item) {
    createCtx().toast({
      kind: 'warn',
      title: '找不到这条视频',
      body: '内容库里没有这个视频，可能已经被删除。',
    });
    return;
  }
  state.page = { ...state.page, video: buildVideoModal(item) };
  ensureVideoTimer();
  publishPage();
}

/** 关掉角落卡与页面并提示「提示已关闭」。 */
function dismissCard(ctx: Ctx): PageSceneView {
  if (!state.page.open && !state.corner.open) {
    return state.page;
  }
  resetPage();
  resetCorner();
  ctx.toast({ kind: 'ok', title: '提示已关闭', body: '锁屏计划仍按原规则执行。' });
  notifyFire();
  return state.page;
}

// 提示条由各模块经 `ctx.toast()` 推入，本模块负责统一计时移除。
installToastExpiry();

// 截图配方与界面用例用 `window.__jjMock.openVideoModal('v1')` 打开视频弹窗。
registerDebugAction('openVideoModal', (id) => {
  openVideo(id);
});

export default {
  'pages.get': (): PageSceneView & { also: { corner: CornerCardView; toast: ToastItem[] } } => ({
    ...state.page,
    also: { corner: state.corner, toast: state.toasts },
  }),

  'toast.get': (): ToastItem[] => [...state.toasts],

  'page-popup': (args: Record<string, unknown>, ctx: Ctx): PageSceneView => {
    const reminder = resolveReminder(args, 'popup');
    if (!reminder) {
      ctx.toast({ kind: 'warn', title: '还没有弹窗提醒', body: '先在提醒管理里新增一条弹窗提醒。' });
      return state.page;
    }
    resetCorner();
    state.page = { open: true, variant: 'popup', card: buildPopupCard(reminder), video: state.page.video };
    notifyFire();
    return state.page;
  },

  'page-prelock': (args: Record<string, unknown>, ctx: Ctx): PageSceneView => {
    const reminder = resolveReminder(args, 'lock');
    if (!reminder) {
      ctx.toast({ kind: 'warn', title: '还没有锁屏提醒', body: '先在提醒管理里新增一条锁屏提醒。' });
      return state.page;
    }
    resetCorner();
    state.page = { open: true, variant: 'prelock', card: buildPrelockCard(reminder), video: state.page.video };
    notifyFire();
    return state.page;
  },

  'page-lock': (args: Record<string, unknown>): PageSceneView => {
    const reminderId = argId(args) || 'r1';
    resetPage();
    publishPage();
    void callCommand('player-start', { preview: true, reminderId });
    return state.page;
  },

  'page-back': (): PageSceneView => {
    if (!state.page.open) {
      return state.page;
    }
    resetPage();
    notifyShell();
    return publishPage();
  },

  'pa-close': (_args: Record<string, unknown>, ctx: Ctx): PageSceneView => dismissCard(ctx),

  'corner-close': (_args: Record<string, unknown>, ctx: Ctx): PageSceneView => dismissCard(ctx),

  'pa-cancel': (args: Record<string, unknown>, ctx: Ctx): PageSceneView => {
    const id = argId(args) || state.page.card?.reminderId || state.corner.reminderId;
    if (!id) {
      return state.page;
    }
    cancelLock(id);
    ctx.toast({ kind: 'ok', title: '本次锁屏已取消', body: '提醒会按原规则重新计时。' });
    return state.page;
  },

  'pa-lock': (args: Record<string, unknown>): PageSceneView => {
    const id = argId(args) || state.page.card?.reminderId || state.corner.reminderId;
    const reminder = state.reminders.find((item) => item.id === id);
    if (!reminder) {
      return state.page;
    }
    startLockFor(reminder);
    notifyFire();
    return state.page;
  },

  'pa-snooze': (args: Record<string, unknown>, ctx: Ctx): PageSceneView => {
    const id = argId(args) || state.page.card?.reminderId || state.corner.reminderId;
    const minutes = clamp(Math.round(Number(args.minutes ?? args.min ?? 5)) || 5, 1, 120);
    if (!id) {
      return state.page;
    }
    snooze(id, minutes);
    ctx.toast({ kind: 'ok', title: `已稍后 ${minutes} 分钟`, body: '到时会再次打开预提醒页面。' });
    return state.page;
  },

  'toast-dismiss': (args: Record<string, unknown>): ToastItem[] => {
    const id = typeof args.id === 'string' ? args.id : '';
    if (id) {
      dropToast(id);
    }
    return [...state.toasts];
  },

  'video-open': (args: Record<string, unknown>): PageSceneView => {
    openVideo(argId(args));
    return state.page;
  },

  'vm-close': (): PageSceneView => {
    if (!state.page.video.open) {
      return state.page;
    }
    resetVideo();
    stopVideoTimer();
    return publishPage();
  },

  'vm-toggle': (args: Record<string, unknown>): PageSceneView => {
    const video = state.page.video;
    if (!video.open) {
      return state.page;
    }
    if (typeof args.percent === 'number') {
      const elapsed = clamp((video.durationSec * args.percent) / 100, 0, video.durationSec);
      return updateVideo({ elapsedSec: elapsed, playing: elapsed < video.durationSec });
    }
    const playing = !video.playing;
    return updateVideo({
      playing,
      elapsedSec: playing && video.elapsedSec >= video.durationSec ? 0 : video.elapsedSec,
    });
  },

  'vm-mute': (args: Record<string, unknown>): PageSceneView => {
    const video = state.page.video;
    if (!video.open) {
      return state.page;
    }
    if (typeof args.volume === 'number') {
      const volume = Math.round(clamp(args.volume, 0, 100));
      return updateVideo({ volume, muted: volume === 0 });
    }
    if (video.muted) {
      const volume = video.volume === 0 ? state.configApplied.volume || 60 : video.volume;
      return updateVideo({ muted: false, volume });
    }
    return updateVideo({ muted: true });
  },

  'vm-max': (): PageSceneView => {
    if (!state.page.video.open) {
      return state.page;
    }
    return updateVideo({ maxed: !state.page.video.maxed });
  },
};
