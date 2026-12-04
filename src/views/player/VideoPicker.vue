<script setup lang="ts">
/**
 * 全部视频面板：随机轮换与全部视频两段。
 *
 * 选完任意一项都立刻切换舞台并关闭面板；点面板外空白同样关闭。
 */
import { computed } from 'vue';

import AppIcon from '../../components/AppIcon.vue';
import { usePlayerStore } from '../../stores/usePlayerStore';

const emit = defineEmits<{
  /** 请求关闭面板。 */
  (event: 'close'): void;
}>();

const store = usePlayerStore();

/** 播放器视图；挂载时已完成首次加载。 */
const view = computed(() => store.state);

/** 把秒数格式化成 `mm:ss`，四舍五入与原型一致。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}

/** 随机换一段：一定不是当前这段（只有一段时重播它）。 */
function randomPick(): void {
  void store.dispatch('video-picker-random');
  emit('close');
}

/** 选指定的视频。 */
function pick(index: number): void {
  void store.dispatch('video-picker-pick', { index });
  emit('close');
}
</script>

<template>
  <div v-if="view" class="pl-picker" id="pl-picker" role="dialog" aria-label="全部视频" @click.self="emit('close')">
    <div class="pl-picker-card">
      <div class="pl-picker-head">
        <strong>全部视频</strong>
        <span>{{ view.videos.length }} 个 · 每次锁屏随机轮换</span>
        <div class="grow"></div>
        <button class="p-btn" data-act="video-picker-close" @click="emit('close')">关闭</button>
      </div>
      <div class="pl-picker-grid">
        <button type="button" class="pl-pick pl-pick-random" data-act="video-picker-random" @click="randomPick">
          <span class="pl-pick-thumb pl-pick-shuffle" aria-hidden="true"><AppIcon name="sliders" :size="18" /></span>
          <span class="pl-pick-meta"><strong>随机轮换</strong><small>这次随机挑一段</small></span>
        </button>
        <button
          v-for="(video, index) in view.videos"
          :key="video.id"
          type="button"
          class="pl-pick"
          data-act="video-picker-pick"
          :data-index="index"
          :data-active="String(index === view.videoIndex)"
          @click="pick(index)"
        >
          <span class="pl-pick-thumb">
            <img :src="video.cover" alt="" width="1280" height="853" loading="lazy">
            <span class="pl-pick-dur">{{ fmt(video.duration) }}</span>
          </span>
          <span class="pl-pick-meta"><strong>{{ video.title }}</strong></span>
        </button>
      </div>
    </div>
  </div>
</template>
