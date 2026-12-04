<script setup lang="ts">
/**
 * 视频预览条：列出可选视频，点一张就切换舞台并从头播放。
 *
 * 滚动位置跟随当前视频，切换后台把当前缩略卡居中显示。
 */
import { computed, nextTick, ref, watch } from 'vue';

import { usePlayerStore } from '../../stores/usePlayerStore';

const store = usePlayerStore();

/** 播放器视图；挂载时已完成首次加载。 */
const view = computed(() => store.state);

/** 缩略条容器。 */
const reelEl = ref<HTMLElement | null>(null);

/** 切换视频：舞台与视频进度由 Mock 重置。 */
function go(index: number): void {
  void store.dispatch('carousel-go', { index });
}

/** 把当前缩略卡滚到中间，仅当内容溢出时移动。 */
async function centerActive(): Promise<void> {
  await nextTick();
  const reel = reelEl.value;
  const index = view.value?.videoIndex ?? 0;
  const card = reel?.children[index];
  if (!reel || !(card instanceof HTMLElement) || reel.scrollWidth <= reel.clientWidth) return;
  reel.scrollTo({ left: card.offsetLeft - reel.clientWidth / 2 + card.clientWidth / 2, behavior: 'smooth' });
}

watch(() => view.value?.videoIndex, () => {
  void centerActive();
});
</script>

<template>
  <div
    v-if="view"
    ref="reelEl"
    class="pl-reel"
    id="p-reel"
    role="list"
    aria-label="视频缩略条"
    :data-count="view.videos.length"
  >
    <button
      v-for="(video, index) in view.videos"
      :key="video.id"
      type="button"
      class="pl-vcard"
      data-act="carousel-go"
      :data-index="index"
      :data-active="String(index === view.videoIndex)"
      :aria-current="index === view.videoIndex"
      :aria-label="`预览 ${video.title}`"
      @click="go(index)"
    >
      <img :src="video.cover" alt="" width="1280" height="853" loading="lazy">
      <span class="pl-vmeta"><strong>{{ video.title }}</strong></span>
    </button>
  </div>
</template>
