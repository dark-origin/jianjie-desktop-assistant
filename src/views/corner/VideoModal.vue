<script setup lang="ts">
/**
 * 视频弹窗：从角落弹窗卡上的视频缩略条打开，播放内容库里的视频封面。
 *
 * 三条关闭路径：叉、点黑底、Esc；控制条支持播放暂停、进度、静音、音量与最大化。
 * 播放进度由 Mock 每 250 毫秒推进，本组件只显示并提供操作入口。
 */
import { computed, onMounted, onUnmounted } from 'vue';

import type { VideoModalView } from '../../api/types';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSchedulerStore } from '../../stores/useSchedulerStore';
import AppIcon from '../../components/AppIcon.vue';

const store = useSchedulerStore();

const EMPTY: VideoModalView = {
  open: false,
  itemId: '',
  title: '',
  cover: '',
  alt: '',
  badge: '',
  durationSec: 0,
  elapsedSec: 0,
  playing: false,
  muted: false,
  volume: 60,
  maxed: false,
};

/** 视频弹窗视图。 */
const video = computed<VideoModalView>(() => store.state?.video ?? EMPTY);
/** 播放进度百分比。 */
const percent = computed(() =>
  video.value.durationSec > 0 ? (video.value.elapsedSec / video.value.durationSec) * 100 : 0,
);

/** 把秒数格式化成 `mm:ss`。 */
function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/** 当前进度文本。 */
const timeText = computed(() => `${fmtClock(video.value.elapsedSec)} / ${fmtClock(video.value.durationSec)}`);

/** 关闭弹窗。 */
function close(): void {
  if (!video.value.open) return;
  void store.dispatch('vm-close');
}

/** 播放或暂停。 */
function toggle(): void {
  void store.dispatch('vm-toggle');
}

/** 拖动进度：按百分比跳转。 */
function seek(event: Event): void {
  const target = event.target as HTMLInputElement;
  void store.dispatch('vm-toggle', { percent: Number(target.value) });
}

/** 开关静音；音量调到 0 以外的值时自动解除静音由 Mock 处理。 */
function toggleMute(): void {
  void store.dispatch('vm-mute');
}

/** 调整本次音量。 */
function setVolume(event: Event): void {
  const target = event.target as HTMLInputElement;
  void store.dispatch('vm-mute', { volume: Number(target.value) });
}

/** 在普通大小与近全屏之间切换。 */
function toggleMax(): void {
  void store.dispatch('vm-max');
}

let stopEscape: (() => void) | null = null;

onMounted(() => {
  stopEscape = registerEscape(ESCAPE_PRIORITIES.videoModal, () => {
    if (!video.value.open) return false;
    close();
    return true;
  });
});

onUnmounted(() => {
  stopEscape?.();
});
</script>

<template>
  <div
    class="vmodal"
    id="video-modal"
    :hidden="!video.open"
    role="dialog"
    aria-modal="true"
    aria-label="视频播放"
    @click.self="close"
  >
    <div class="vm-card" id="vm-card" :data-max="video.maxed ? 'true' : 'false'">
      <div class="vm-head">
        <span class="vm-brand">简颉 · 视频</span>
        <strong class="vm-title" id="vm-title">{{ video.title }}</strong>
        <div class="grow" />
        <button type="button" class="p-btn p-icon" data-act="vm-close" aria-label="关闭视频" @click="close">
          <AppIcon name="close" :size="12" />
        </button>
      </div>
      <div class="vm-stage" data-act="vm-toggle" aria-label="播放或暂停视频" @click="toggle">
        <img id="vm-img" :src="video.cover" :alt="video.alt" width="1280" height="853" />
        <span class="vm-badge" id="vm-badge">{{ video.badge }}</span>
      </div>
      <div class="vm-controls">
        <span class="p-time" id="vm-time">{{ timeText }}</span>
        <button
          type="button"
          class="p-btn p-icon"
          data-act="vm-toggle"
          id="vm-play"
          :aria-label="video.playing ? '暂停' : '播放'"
          @click="toggle"
        >
          <AppIcon :name="video.playing ? 'pause' : 'play'" :size="13" />
        </button>
        <input
          class="p-vol vm-seek"
          id="vm-seek"
          type="range"
          min="0"
          max="100"
          :value="percent"
          aria-label="视频播放进度"
          @input="seek"
        />
        <button
          type="button"
          class="p-btn p-icon"
          data-act="vm-mute"
          id="vm-mute"
          aria-label="静音"
          :aria-pressed="video.muted ? 'true' : 'false'"
          @click="toggleMute"
        >
          <svg class="od-icon" style="--od-icon-size: 14px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
            <path d="M4 9v6h4l5 4V5L8 9z" />
            <path d="M17 8.5a5 5 0 0 1 0 7" />
          </svg>
        </button>
        <input
          class="p-vol vm-vol"
          id="vm-vol"
          type="range"
          min="0"
          max="100"
          :value="video.volume"
          aria-label="视频音量"
          @input="setVolume"
        />
        <button type="button" class="p-btn" data-act="vm-max" @click="toggleMax">
          {{ video.maxed ? '还原' : '最大化' }}
        </button>
      </div>
    </div>
  </div>
</template>
