<script setup lang="ts">
/**
 * 整屏提醒页容器：透明底、左上角返回按钮与位置标签、按落点定位的卡片。
 *
 * 卡片数据来自会话视图，本组件不做业务判断：按卡片类型决定渲染弹窗页还是
 * 预提醒页，关闭动作统一交给会话层。Esc 与点卡片外空白也归这里处理。
 */
import { computed, onMounted, onUnmounted } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSessionStore } from '../../stores/useSessionStore';
import { useShellStore } from '../../stores/useShellStore';
import PopupPage from './PopupPage.vue';
import PrelockPage from './PrelockPage.vue';

const props = defineProps<{
  /** 当前要展示的卡片数据。 */
  card: ReminderCardView;
}>();

const session = useSessionStore();
const shell = useShellStore();

/** 锁屏型卡片进预提醒页，其余进弹窗页。 */
const isPrelock = computed(() => props.card.kind === 'lock');
/** 左上角标签：页面形态与落点显示名。 */
const tagText = computed(() => `${isPrelock.value ? '预提醒页面' : '弹窗页面'} · ${props.card.positionLabel}`);
/** 无障碍名称。 */
const ariaLabel = computed(() => (isPrelock.value ? '预提醒页面' : '弹窗页面'));

/** 收起当前页面：叉、知道了、点空白、Esc 与返回设置都走它。 */
function dismiss(): void {
  void session.dispatch('session_dismiss');
}

/** 返回设置中心：先收起整屏页，再打开设置窗口。 */
function backToSettings(): void {
  void session.dispatch('session_dismiss');
  void shell.dispatch('window_open', { target: 'settings' });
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
    <div class="ps-top">
      <button type="button" class="ps-back" data-act="page-back" aria-label="返回设置中心" @click="backToSettings">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M15 5l-7 7 7 7" />
        </svg>
        返回设置
      </button>
      <span class="ps-tag" id="ps-tag">{{ tagText }}</span>
    </div>
    <PrelockPage v-if="isPrelock" :card="card" />
    <PopupPage v-else :card="card" />
  </figure>
</template>
