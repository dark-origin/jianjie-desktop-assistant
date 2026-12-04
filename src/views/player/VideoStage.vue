<script setup lang="ts">
/**
 * 视频舞台：当前视频的封面/真实视频、单视频进度条与全屏按钮。
 *
 * 视频播不播由播放器命令 `p-toggle` 决定，与整段休息的暂停互不影响；
 * `<video>` 的播放状态跟随视图里的 `videoPlaying` 同步，进度由 Mock 推进。
 */
import { computed, nextTick, ref, watch } from 'vue';

import { usePlayerStore } from '../../stores/usePlayerStore';
import { useSessionStore } from '../../stores/useSessionStore';
import VideoReel from './VideoReel.vue';

const emit = defineEmits<{
  /** 请求打开「全部视频」面板。 */
  (event: 'picker-open'): void;
}>();

const store = usePlayerStore();
const session = useSessionStore();

/** 播放器视图；挂载时已完成首次加载。 */
const view = computed(() => store.state);

/** 当前视频。 */
const current = computed(() => view.value?.videos[view.value.videoIndex] ?? null);

/** 原生视频元素。 */
const videoEl = ref<HTMLVideoElement | null>(null);

/** 发一条播放器命令，失败由通道统一提示。 */
function run(name: string, args?: Record<string, unknown>): void {
  void store.dispatch(name, args);
}

/** 切换舞台全屏；背景图模式由后端拒绝并给出提示。 */
function toggleFullscreen(): void {
  void session.dispatch('session_stage_fullscreen', { on: !view.value?.stageFullscreen });
}

/** 把秒数格式化成 `mm:ss`，四舍五入与原型一致。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}

/** 当前视频的播放百分比。 */
const percent = computed(() => {
  const duration = view.value?.videoDuration ?? 0;
  return duration > 0 ? Math.min(100, ((view.value?.videoElapsed ?? 0) / duration) * 100) : 0;
});

/** 视图进度与 `<video>` 实际进度的容忍差（秒），小于它不回写，避免抖动。 */
const SEEK_TOLERANCE_SEC = 0.5;

/** 单视频进度文案。 */
const timeText = computed(() => `${fmt(view.value?.videoElapsed ?? 0)} / ${fmt(view.value?.videoDuration ?? 0)}`);

/**
 * 让 `<video>` 的播放位置对齐视图里的 `videoElapsed`。
 *
 * 拖动单视频进度条时 Mock 只更新视图，这里才真正改播放位置；不调用 play，
 * 播放状态仍由 `videoPlaying` 决定，因此不会因为拖动重新起播或循环回写。
 */
function syncSeek(): void {
  const el = videoEl.value;
  const target = view.value?.videoElapsed;
  if (!el || typeof target !== 'number' || !Number.isFinite(target) || target < 0) return;
  if (Math.abs(el.currentTime - target) <= SEEK_TOLERANCE_SEC) return;
  try {
    el.currentTime = target;
  } catch (error) {
    console.error('[player] 同步视频播放位置失败，等待 canplay 后重试', {
      operation: 'HTMLVideoElement.currentTime',
      target,
      currentTime: el.currentTime,
      readyState: el.readyState,
      error,
    });
    // 元数据未就绪时浏览器可能拒绝设置播放位置，`canplay` 后会再次对齐。
  }
}

/** 把 `<video>` 的播放/音量状态同步到视图。 */
async function syncVideo(): Promise<void> {
  const el = videoEl.value;
  const item = current.value;
  if (!el || !item) return;
  el.muted = Boolean(view.value?.muted);
  el.volume = Math.max(0, Math.min(1, (view.value?.volume ?? 0) / 100));
  syncSeek();
  if (!view.value?.videoPlaying) {
    el.pause();
    return;
  }
  await nextTick();
  try {
    await el.play();
  } catch (error) {
    console.error('[player] 自动播放视频被浏览器拒绝', {
      operation: 'HTMLVideoElement.play',
      videoId: item.id,
      source: item.src,
      muted: el.muted,
      error,
    });
    // 浏览器可能在无用户手势时拒绝自动播放，画面仍显示封面，用户点一下即可播放。
  }
}

watch(() => view.value?.videoElapsed, syncSeek);

watch(
  [
    () => view.value?.videoPlaying,
    () => view.value?.muted,
    () => view.value?.volume,
    () => view.value?.videoIndex,
  ],
  () => {
    void syncVideo();
  },
  { immediate: true },
);

/** 拖动单视频进度条。 */
function seek(event: Event): void {
  const percentValue = Number((event.target as HTMLInputElement).value);
  run('p-seek', { percent: percentValue });
}
</script>

<template>
  <div v-if="view" class="pl-media" id="p-media">
    <div class="pl-carousel" id="p-carousel">
      <div
        class="pl-stage"
        id="p-stage"
        :data-playing="String(view.videoPlaying)"
        :data-real="String(view.videoHasFile)"
        :data-fs="String(view.stageFullscreen)"
      >
        <img id="p-stage-img" :src="current?.cover || ''" :alt="current?.title || ''" width="1280" height="853">
        <video id="p-video" ref="videoEl" playsinline loop preload="metadata" :poster="current?.cover || undefined" :src="current?.src || undefined" @canplay="syncVideo"></video>
        <button type="button" class="pl-stage-hit" data-act="p-toggle" aria-label="播放或暂停" @click="run('p-toggle')"></button>
        <span class="pl-fs-hint" id="pl-fs-hint">全屏播放 · Esc 退出</span>
        <span class="pl-stage-meta"><strong id="p-stage-title">{{ current?.title }}</strong><span id="p-stage-dur">{{ fmt(view.videoDuration) }}</span></span>
        <div class="pl-stage-bar">
          <button class="p-btn p-icon" data-act="p-toggle" id="p-vplay" :aria-label="view.videoPlaying ? '暂停' : '播放'" @click="run('p-toggle')">
            <svg v-if="view.videoPlaying" class="od-icon" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 5v14M15 5v14" /></svg>
            <svg v-else class="od-icon" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M8 5l11 7-11 7z" /></svg>
          </button>
          <span class="p-time" id="p-vtime">{{ timeText }}</span>
          <input class="p-vol" id="p-seek" type="range" min="0" max="100" :value="percent" aria-label="视频播放进度" @input="seek">
          <button class="p-btn p-icon" data-act="p-full" id="p-full" :aria-label="view.stageFullscreen ? '退出全屏' : '全屏播放'" :title="view.stageFullscreen ? '退出全屏（Esc）' : '全屏'" @click="toggleFullscreen">
            <svg class="od-icon p-fs-in" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M20 15v5h-5M4 15v5h5" /></svg>
            <svg class="od-icon p-fs-out" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 3v5H4M21 8h-5V3M21 16h-5v5M9 21v-5H4" /></svg>
          </button>
        </div>
      </div>
      <div class="pl-carousel-bar">
        <span class="pl-carousel-label">视频预览</span>
        <div class="grow"></div>
        <button class="p-btn" data-act="video-list" aria-label="列出全部视频" @click="emit('picker-open'); run('video-list')">全部视频</button>
      </div>
      <VideoReel />
    </div>
  </div>
</template>
