/**
 * @file 07 提醒页面与提示条的命令处理器。
 *
 * 提醒页与角落卡的开关已交给 Rust 会话状态机，本文件只剩视频弹窗与两条只读命令：
 * 视频弹窗的打开、关闭与播放控制，状态写在 `state.videoModal`，每次改动后发
 * `video://changed`；该弹窗只存在于弹窗提醒窗口内，与共享数据无关。
 *
 * `toast.get` 读的是原生命令 `toast_list`，提示条队列由 Rust 维护。
 */
import { callCommand } from '../../api/commands';
import { EVENT_NAMES } from '../../api/events';
import type { Id, ToastItem, VideoModalView } from '../../api/types';
import { createCtx } from '../context';
import { registerDebugAction } from '../debug';
import { emit } from '../emitter';
import { buildVideoModal, findVideo, patchVideo, resetVideo } from '../ops/page-views';
import { state } from '../state';

/** 视频弹窗的进度推进间隔（毫秒），与原型 250 毫秒一致。 */
const VIDEO_TICK_MS = 250;

/** 视频弹窗的进度计时器，关闭后置空。 */
let videoTimer: ReturnType<typeof setInterval> | undefined;

/** 把数值夹到区间内。 */
function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/** 广播视频弹窗状态并返回它。 */
function publishVideo(): VideoModalView {
  emit(EVENT_NAMES.videoModalChanged, state.videoModal);
  return state.videoModal;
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
    const video = state.videoModal;
    if (!video.open) {
      stopVideoTimer();
      return;
    }
    if (!video.playing || video.durationSec <= 0) {
      return;
    }
    const elapsed = Math.min(video.durationSec, video.elapsedSec + VIDEO_TICK_MS / 1000);
    patchVideo({ elapsedSec: elapsed, playing: elapsed < video.durationSec });
    publishVideo();
  }, VIDEO_TICK_MS);
}

/** 改视频弹窗状态、推进计时器并广播。 */
function updateVideo(patch: Partial<VideoModalView>): VideoModalView {
  patchVideo(patch);
  ensureVideoTimer();
  return publishVideo();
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
  state.videoModal = buildVideoModal(item);
  ensureVideoTimer();
  publishVideo();
}

// 截图配方与界面用例用 `window.__jjMock.openVideoModal('v1')` 打开视频弹窗。
registerDebugAction('openVideoModal', (id) => {
  openVideo(id);
});

export default {
  'pages.get': (): { video: VideoModalView } => ({ video: state.videoModal }),

  'toast.get': (): Promise<ToastItem[]> => callCommand<ToastItem[]>('toast_list'),

  'video-open': (args: Record<string, unknown>): VideoModalView => {
    openVideo(typeof args.id === 'string' ? args.id : '');
    return state.videoModal;
  },

  'vm-close': (): VideoModalView => {
    if (!state.videoModal.open) {
      return state.videoModal;
    }
    resetVideo();
    stopVideoTimer();
    return publishVideo();
  },

  'vm-toggle': (args: Record<string, unknown>): VideoModalView => {
    const video = state.videoModal;
    if (!video.open) {
      return video;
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

  'vm-mute': (args: Record<string, unknown>): VideoModalView => {
    const video = state.videoModal;
    if (!video.open) {
      return video;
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

  'vm-max': (): VideoModalView => {
    if (!state.videoModal.open) {
      return state.videoModal;
    }
    return updateVideo({ maxed: !state.videoModal.maxed });
  },
};
