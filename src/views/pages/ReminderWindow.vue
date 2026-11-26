<script setup lang="ts">
/**
 * 卡片窗口的根：`popup` 与 `prelock` 共用。
 *
 * 会话是角落形态时渲染 `CornerCard`，整屏形态时渲染 `PageScene`。卡片尺寸变化后
 * 上报给 Rust，由它决定窗口大小与位置；窗口在隐藏状态下不会触发
 * `requestAnimationFrame`，所以这里用 `nextTick` 加同步测量。
 */
import { computed, nextTick, onMounted, watch } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';
import CornerCard from '../corner/CornerCard.vue';
import PageScene from './PageScene.vue';

const { mode } = defineProps<{
  /** 渲染范围：联调台里角落卡与整屏页分开挂载，避免同一张卡出现两次。 */
  mode?: 'both' | 'page' | 'corner';
}>();

const session = useSessionStore();

/** 本窗口负责的会话类型；联调台没有 `dataset.win`，两个都处理。 */
const ownKind = (() => {
  const win = document.body.dataset.win;
  return win === 'popup' || win === 'prelock' ? win : null;
})();

/** 当前会话；未加载时为 `null`。 */
const view = computed(() => session.state);

/** 卡片数据；不是本窗口负责的会话类型时为 `null`，避免隐藏窗口上报尺寸。 */
const card = computed(() => {
  const current = view.value;
  if (!current || !current.card) return null;
  if (ownKind && current.kind !== ownKind) return null;
  return current.card;
});

/** 是否整屏形态。 */
const fullscreen = computed(() => view.value?.form === 'fullscreen');

/** 是否渲染整屏页。 */
const showPage = computed(() => Boolean(card.value) && fullscreen.value && mode !== 'corner');

/** 是否渲染角落卡。 */
const showCorner = computed(() => Boolean(card.value) && !fullscreen.value && mode !== 'page');

/**
 * 量一次卡片尺寸并上报。
 *
 * 用同步的 `getBoundingClientRect()`，不依赖下一帧。
 */
function reportSize(): void {
  const node = document.querySelector<HTMLElement>('[data-card-root]');
  if (!node) return;
  const rect = node.getBoundingClientRect();
  const width = Math.ceil(rect.width);
  const height = Math.ceil(rect.height);
  if (width > 0 && height > 0) {
    void session.dispatch('session_card_fit', { width, height });
  }
}

/** 内容变化后等 DOM 更新完再量一次。 */
function scheduleMeasure(): void {
  void nextTick(() => reportSize());
}

watch(
  () => [card.value?.reminderId, card.value?.title, card.value?.text, fullscreen.value],
  () => scheduleMeasure(),
);

onMounted(() => {
  scheduleMeasure();
});
</script>

<template>
  <div
    v-if="card && (showPage || showCorner)"
    class="reminder-root"
    data-card-root
    :data-kind="view?.kind ?? 'card'"
    :data-form="fullscreen ? 'fullscreen' : 'corner'"
  >
    <PageScene v-if="showPage" :card="(card as ReminderCardView)" />
    <CornerCard v-else :corner="card" />
  </div>
</template>

<style>
.reminder-root {
  height: 100%;
}
</style>
