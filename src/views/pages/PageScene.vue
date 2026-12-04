<script setup lang="ts">
/**
 * 整屏提醒页容器：透明底，中央只放一张提醒卡片。
 *
 * 需求：弹窗时只应该有一个中间卡片，不包含左上角的返回按钮与页面标签，
 * 所以这里不再渲染任何额外控件；标签只保留给屏幕阅读器的隐藏文本。
 * 卡片数据来自会话视图，本组件不做业务判断：统一渲染 {@link ReminderPageCard}，
 * 弹窗与预提醒只在卡片内部的内容区不同。Esc 与点卡片外空白也归这里处理。
 */
import { computed, onMounted, onUnmounted } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSessionStore } from '../../stores/useSessionStore';
import ReminderPageCard from './ReminderPageCard.vue';

const props = defineProps<{
  /** 当前要展示的卡片数据。 */
  card: ReminderCardView;
}>();

const session = useSessionStore();

/** 锁屏型卡片是预提醒页，其余是弹窗页。 */
const isPrelock = computed(() => props.card.kind === 'lock');
/** 页面形态与落点显示名，只给屏幕阅读器。 */
const tagText = computed(() => `${isPrelock.value ? '预提醒页面' : '弹窗页面'} · ${props.card.positionLabel}`);
/** 无障碍名称。 */
const ariaLabel = computed(() => (isPrelock.value ? '预提醒页面' : '弹窗页面'));

/** 收起当前页面：叉、知道了、点空白与 Esc 都走它。 */
function dismiss(): void {
  void session.dispatch('session_dismiss');
}

let stopEscape: (() => void) | null = null;

onMounted(() => {
  stopEscape = registerEscape(ESCAPE_PRIORITIES.pageScene, () => {
    dismiss();
    return true;
  });
});

onUnmounted(() => {
  stopEscape?.();
});
</script>

<template>
  <figure class="page-scene" id="page-scene" :aria-label="ariaLabel" @click.self="dismiss">
    <span class="sr-only">{{ tagText }}</span>
    <ReminderPageCard :card="card" fullscreen />
  </figure>
</template>
