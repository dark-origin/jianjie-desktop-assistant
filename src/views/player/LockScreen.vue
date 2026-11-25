<script setup lang="ts">
/**
 * 健康锁屏：顶栏 / 主体（任务面板 + 文案与视频轮播）/ 底栏三段布局。
 *
 * 所有行为走播放器 store 的命令；本组件只保存「全部视频面板是否打开」与
 * 输入框文字这类纯界面状态，并按设置里的退出方式处理点击/双击退出。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { usePlayerStore } from '../../stores/usePlayerStore';
import { useSettingsStore } from '../../stores/useSettingsStore';
import { useShellStore } from '../../stores/useShellStore';
import CompleteLayer from './CompleteLayer.vue';
import TaskRail from './TaskRail.vue';
import VideoPicker from './VideoPicker.vue';
import VideoStage from './VideoStage.vue';

const store = usePlayerStore();
const settings = useSettingsStore();
const shell = useShellStore();

/** 播放器视图；首帧可能尚未加载。 */
const view = computed(() => store.state);

/** 全部视频面板的开合，纯界面状态。 */
const pickerOpen = ref(false);

/** 整段休息进度条的 DOM，用于拖动与聚焦。 */
const progressEl = ref<HTMLElement | null>(null);

/** 是否正在拖动进度条。 */
let dragging = false;

/** 退出方式，决定点击/双击空白是否关闭锁屏。 */
const exitMethod = computed(() => settings.state?.config.exitMethod ?? 'button');

/** 把秒数格式化成 `mm:ss`，四舍五入与原型一致。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}

/** 已休息时长文案。 */
const elapsedText = computed(() => fmt(view.value?.elapsedSec ?? 0));

/** 本次休息总时长文案。 */
const durationText = computed(() => fmt(view.value?.durationSec ?? 0));

/** 剩余时长文案。 */
const remainText = computed(() => fmt(Math.max(0, (view.value?.durationSec ?? 0) - (view.value?.elapsedSec ?? 0))));

/** 进度条百分比。 */
const percent = computed(() => {
  const total = view.value?.durationSec ?? 0;
  return total > 0 ? Math.min(100, ((view.value?.elapsedSec ?? 0) / total) * 100) : 0;
});

/** 发一条播放器命令，失败由通道统一提示。 */
function run(name: string, args?: Record<string, unknown>): void {
  void store.dispatch(name, args);
}

/** 把指针位置换算成百分比并跳转。 */
function seekAt(event: PointerEvent): void {
  const el = progressEl.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  if (rect.width <= 0) return;
  const pct = Math.min(100, Math.max(0, ((event.clientX - rect.left) / rect.width) * 100));
  run('player-seek', { percent: pct });
}

/** 开始拖动：先跳一次，再跟随指针。 */
function startDrag(event: PointerEvent): void {
  dragging = true;
  seekAt(event);
  window.addEventListener('pointermove', onDragMove);
  window.addEventListener('pointerup', endDrag, { once: true });
}

/** 拖动中持续跳转。 */
function onDragMove(event: PointerEvent): void {
  if (dragging) seekAt(event);
}

/** 结束拖动并清理监听。 */
function endDrag(): void {
  dragging = false;
  window.removeEventListener('pointermove', onDragMove);
}

/** 进度条上的方向键 ±5 秒，回车/空格暂停继续。 */
function onProgressKey(event: KeyboardEvent): void {
  const current = view.value?.elapsedSec ?? 0;
  if (event.key === 'ArrowRight') {
    event.preventDefault();
    run('player-seek', { seconds: current + 5 });
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault();
    run('player-seek', { seconds: current - 5 });
  } else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault();
    run('player-toggle');
  }
}

/** 点击整屏底图退出（仅「单击空白处」方式且非预览）。 */
function onBackdropClick(): void {
  if (!view.value?.preview && exitMethod.value === 'click') {
    run('player-exit');
  }
}

/** 双击媒体区退出（预览态始终可用，「双击空白处」方式正式休息也生效）。 */
function onMediaDblClick(): void {
  if (view.value?.preview || exitMethod.value === 'doubleClick') {
    run('player-exit');
  }
}

/** 调节本次音量。 */
function setVolume(event: Event): void {
  const value = Number((event.target as HTMLInputElement).value);
  run('player-volume', { volume: value });
}

/** 白噪音按钮文字。 */
const soundText = computed(() => `白噪音 ${view.value?.whiteNoise ? '开' : '关'}`);

/** 舞台全屏时弹层内的第一步 Esc 先退全屏。 */
let unregister: () => void = () => {};

onMounted(() => {
  document.addEventListener('pointerup', endDrag);
  unregister = registerEscape(ESCAPE_PRIORITIES.lockScreen, () => {
    if (!view.value?.open) return false;
    if (view.value.stageFullscreen) {
      run('p-full');
      return true;
    }
    if (view.value.preview || exitMethod.value === 'esc') {
      run('player-exit');
      return true;
    }
    return false;
  });
});

onBeforeUnmount(() => {
  unregister();
  document.removeEventListener('pointerup', endDrag);
  endDrag();
});

/** 锁屏打开时把焦点放到进度条，方向键立即生效。 */
watch(
  () => view.value?.open,
  (open) => {
    if (!open) {
      pickerOpen.value = false;
      return;
    }
    void nextTick(() => progressEl.value?.focus());
  },
  { immediate: true },
);
</script>

<template>
  <div v-if="view" class="player" id="player" :hidden="!view.open" :data-mode="view.mode" role="dialog" aria-modal="true" aria-label="健康锁屏播放器">
    <img class="pl-bg" id="pl-bg" :src="view.bg || '/assets/stock/plant.jpg'" alt="" aria-hidden="true" @click="onBackdropClick">
    <div class="pl-shade" aria-hidden="true"></div>

    <div class="p-top">
      <span class="p-brand"><i></i>简颉 · 健康时刻</span>
      <span class="pl-when" id="pl-when">{{ view.when }}</span>
      <div class="grow"></div>
      <span v-if="shell.state?.paused" class="p-preview">提醒已暂停</span>
      <span class="pl-remain">剩余 <b id="p-remain">{{ remainText }}</b></span>
      <span v-if="view.preview" class="p-preview" id="p-preview">预览模式</span>
    </div>

    <div class="pl-main" id="pl-main" @dblclick="onMediaDblClick">
      <div class="pl-copy">
        <p class="pl-kicker" id="pl-kicker">{{ view.kicker }}</p>
        <h2 class="pl-tip" id="p-tip">{{ view.title || '休息一下' }}</h2>
        <div v-show="view.body" class="pl-sub" id="pl-body">{{ view.body }}</div>
        <div class="pl-countdown" aria-live="off">
          <b id="p-countdown">{{ remainText }}</b>
          <span>距离休息完成还有</span>
        </div>
      </div>

      <VideoStage v-if="view.videos.length" @picker-open="pickerOpen = true" />

      <TaskRail />
    </div>

    <div class="p-bottom">
      <div
        ref="progressEl"
        class="p-progress"
        id="p-progress"
        role="slider"
        tabindex="0"
        aria-label="播放进度"
        aria-valuemin="0"
        aria-valuemax="100"
        :aria-valuenow="Math.round(percent)"
        :aria-valuetext="`${elapsedText}，共 ${durationText}`"
        @pointerdown="startDrag"
        @keydown="onProgressKey"
      >
        <span class="p-fill" id="p-fill" :style="{ width: `${percent}%` }"></span>
        <span class="p-knob" id="p-knob" :style="{ left: `${percent}%` }"></span>
      </div>
      <div class="p-controls">
        <span class="p-time" id="p-time">{{ elapsedText }} / {{ durationText }}</span>
        <button class="p-btn p-icon" data-act="player-toggle" id="p-play" :aria-label="view.playing ? '暂停' : '继续播放'" @click="run('player-toggle')">
          <svg v-if="view.playing" class="od-icon" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 5v14M15 5v14" /></svg>
          <svg v-else class="od-icon" style="--od-icon-size: 13px" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M8 5l11 7-11 7z" /></svg>
        </button>
        <button class="p-btn p-icon" data-act="player-mute" id="p-mute" aria-label="静音" :aria-pressed="view.muted" @click="run('player-mute')">
          <svg class="od-icon" style="--od-icon-size: 14px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9v6h4l5 4V5L8 9z" /><path d="M17 8.5a5 5 0 0 1 0 7" /></svg>
        </button>
        <input class="p-vol" id="p-vol" type="range" min="0" max="100" :value="view.muted ? 0 : view.volume" aria-label="本次音量" @input="setVolume">
        <button class="p-btn" data-act="player-sound" id="p-sound" :aria-pressed="view.whiteNoise" @click="run('player-sound')">{{ soundText }}</button>
        <span class="p-hint" id="p-hint">{{ view.exitHint }}</span>
        <div class="grow"></div>
        <button class="p-btn" data-act="player-exit" id="p-exit" @click="run('player-exit')">{{ view.exitButtonText }}</button>
        <button class="p-btn p-done" data-act="player-complete" @click="run('player-complete')">休息完成</button>
      </div>
    </div>

    <CompleteLayer />
    <VideoPicker v-if="pickerOpen && view.videos.length" @close="pickerOpen = false" />
  </div>
</template>

<style src="../../styles/modules/08-player.css"></style>
