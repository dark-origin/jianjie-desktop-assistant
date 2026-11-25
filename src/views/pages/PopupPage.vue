<script setup lang="ts">
/**
 * 弹窗页卡片：分类说明、标题、正文、当前时间与自动收起倒计时。
 *
 * 自动收起按提醒的「弹出时长」每秒减一，减到零关闭页面；选「不自动收起」时
 * 只显示文案并一直留着。倒计时是纯显示状态，提醒规则仍由 Mock 决定。
 */
import { computed, onUnmounted, ref, watch } from 'vue';

import type { PageCardView } from '../../api/types';
import { useClock } from '../../composables/useClock';

const props = defineProps<{
  /** 弹窗页卡片数据。 */
  card: PageCardView;
}>();

const emit = defineEmits<{
  /** 自动收起倒计时归零，请求关闭页面。 */
  close: [];
}>();

/** 当前时间，任务栏时钟同一份实现。 */
const clock = useClock();

/** 自动收起剩余秒数。 */
const remaining = ref(props.card.countdownSec);

/** 倒计时计时器。 */
let timer: ReturnType<typeof setInterval> | undefined;

/** 兜底说明文案：0 秒表示不自动收起。 */
const holdText = computed(() =>
  props.card.holdSec > 0 ? `${remaining.value} 秒后自动收起` : '不自动收起',
);

/** 停掉倒计时。 */
function stopCountdown(): void {
  clearInterval(timer);
  timer = undefined;
}

/** 按当前卡片重开倒计时。 */
function startCountdown(): void {
  stopCountdown();
  remaining.value = props.card.countdownSec;
  if (props.card.holdSec <= 0) return;
  timer = setInterval(() => {
    remaining.value = Math.max(0, remaining.value - 1);
    if (remaining.value === 0) {
      stopCountdown();
      emit('close');
    }
  }, 1000);
}

watch(
  () => [props.card.reminderId, props.card.countdownSec],
  () => startCountdown(),
  { immediate: true },
);

onUnmounted(stopCountdown);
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
    <button type="button" class="ps-close" data-act="page-back" aria-label="关闭" title="关闭" @click="emit('close')">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        <path d="M6 6l12 12M18 6L6 18" />
      </svg>
    </button>
    <div class="ps-inner">
      <p class="ps-kicker" id="ps-kicker">{{ card.kicker }}</p>
      <h2 class="ps-title" id="ps-title">{{ card.title }}</h2>
      <div class="ps-text" id="ps-text">{{ card.body }}</div>
      <div class="ps-foot ps-popup-only">
        <span class="ps-time" id="ps-time">{{ clock }}</span>
        <span class="ps-hold" id="ps-hold">{{ holdText }}</span>
        <button type="button" class="btn btn-primary" data-act="page-back" @click="emit('close')">知道了</button>
      </div>
    </div>
  </div>
</template>
