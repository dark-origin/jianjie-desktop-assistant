<script setup lang="ts">
/**
 * 弹窗页卡片：分类说明、标题、正文、当前时间与自动收起说明。
 *
 * 停留计时由会话层负责，本组件只把后端下发的剩余秒数显示出来；
 * 后端把卡片收起后，整屏页随会话视图一起消失，所以这里不再自己计时。
 */
import { computed, onUnmounted, ref } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';

const props = defineProps<{
  /** 弹窗页卡片数据。 */
  card: ReminderCardView;
}>();

const session = useSessionStore();

/** 时钟刷新间隔，毫秒；只做显示，不参与提醒规则。 */
const CLOCK_REFRESH_MS = 30_000;

/**
 * 按本地时间格式化为两位小时与分钟的 `HH:MM`。
 *
 * @param date 要格式化的时刻，默认当前时间。
 * @returns `HH:MM` 文本。
 */
function formatClock(date = new Date()): string {
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  return `${hours}:${minutes}`;
}

/** 卡片右下角的当前时间。 */
const clock = ref(formatClock());

const clockTimer = setInterval(() => {
  clock.value = formatClock();
}, CLOCK_REFRESH_MS);

onUnmounted(() => {
  clearInterval(clockTimer);
});

/** 自动收起说明：停留时长为 0 表示一直留着。 */
const holdText = computed(() =>
  props.card.holdSec > 0 ? `${props.card.countdownSec} 秒后自动收起` : '不自动收起',
);

/** 收起弹窗卡：交给会话层决定提醒接下来怎么走。 */
function dismiss(): void {
  void session.dispatch('session_dismiss');
}
</script>

<template>
  <div
    class="ps-card"
    id="ps-card"
    :data-pos="card.position"
    data-variant="popup"
    role="alertdialog"
    aria-live="polite"
  >
    <img class="ps-card-bg" id="ps-bg" :src="card.img" :alt="card.alt" aria-hidden="true" />
    <span class="ps-card-scrim" aria-hidden="true" />
    <button type="button" class="ps-close" data-act="page-back" aria-label="关闭" title="关闭" @click="dismiss">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        <path d="M6 6l12 12M18 6L6 18" />
      </svg>
    </button>
    <div class="ps-inner">
      <p class="ps-kicker" id="ps-kicker">{{ card.kicker }}</p>
      <h2 class="ps-title" id="ps-title">{{ card.title }}</h2>
      <div class="ps-text" id="ps-text">{{ card.text }}</div>
      <div class="ps-foot ps-popup-only">
        <span class="ps-time" id="ps-time">{{ clock }}</span>
        <span class="ps-hold" id="ps-hold">{{ holdText }}</span>
        <button type="button" class="btn btn-primary" data-act="page-back" @click="dismiss">知道了</button>
      </div>
    </div>
  </div>
</template>
