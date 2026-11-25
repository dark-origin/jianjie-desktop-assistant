<script setup lang="ts">
/**
 * 预提醒页卡片：锁屏前的倒计时、稍后选项与「取消锁屏 / 现在锁屏」两个按钮。
 *
 * 倒计时每秒减一，剩 5 秒及更少时数字转警示色；预提醒信息里的 `{remaining}`
 * 与倒计时同步刷新（修需求 07:298）。减到零时直接请求进入正式锁屏。
 */
import { computed, onUnmounted, ref, watch } from 'vue';

import type { PageCardView } from '../../api/types';
import { useSchedulerStore } from '../../stores/useSchedulerStore';

const props = defineProps<{
  /** 预提醒页卡片数据。 */
  card: PageCardView;
}>();

const emit = defineEmits<{
  /** 点卡片右上角的叉：只关页面，不改提醒规则。 */
  close: [];
}>();

const store = useSchedulerStore();

/** 距离进入健康锁屏的剩余秒数。 */
const remaining = ref(props.card.countdownSec);

/** 倒计时计时器。 */
let timer: ReturnType<typeof setInterval> | undefined;

/** 把秒数格式化成 `mm:ss`。 */
function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/** 把秒数格式化成「3 分 20 秒」，与预提醒信息里的剩余时间一致。 */
function fmtSpan(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (!minutes) return `${rest} 秒`;
  return `${minutes} 分${rest ? ` ${rest} 秒` : '钟'}`;
}

/** 大倒计时文本。 */
const countText = computed(() => fmtClock(remaining.value));
/** 剩 5 秒及更少（且未归零）时用警示色。 */
const urgent = computed(() => remaining.value > 0 && remaining.value <= 5);
/** 预提醒信息：按当前剩余时间替换 `{remaining}`。 */
const bodyText = computed(() =>
  (props.card.preBody || props.card.body).replace(/\{remaining\}/g, fmtSpan(remaining.value)),
);

/** 停掉倒计时。 */
function stopCountdown(): void {
  clearInterval(timer);
  timer = undefined;
}

/** 直接进入正式锁屏。 */
function lockNow(): void {
  stopCountdown();
  void store.dispatch('pa-lock', { reminderId: props.card.reminderId });
}

/** 按当前卡片重开倒计时，归零时进入锁屏。 */
function startCountdown(): void {
  stopCountdown();
  remaining.value = props.card.countdownSec;
  if (props.card.countdownSec <= 0) {
    lockNow();
    return;
  }
  timer = setInterval(() => {
    remaining.value = Math.max(0, remaining.value - 1);
    if (remaining.value === 0) {
      lockNow();
    }
  }, 1000);
}

/** 点稍后选项：交给 Mock 重排下次触发并收起页面。 */
function snooze(minutes: number): void {
  stopCountdown();
  void store.dispatch('pa-snooze', { reminderId: props.card.reminderId, minutes });
}

/** 取消本次锁屏。 */
function cancel(): void {
  stopCountdown();
  void store.dispatch('pa-cancel', { reminderId: props.card.reminderId });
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
    data-variant="prelock"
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
      <div class="ps-text" id="ps-text">{{ bodyText }}</div>
      <div class="ps-count ps-lock-only">
        <b id="ps-count-num" :class="{ 'is-urgent': urgent }">{{ countText }}</b>
        <span>后进入健康锁屏</span>
      </div>
      <div class="ps-snooze ps-lock-only">
        <span class="ps-snooze-label">稍后提醒</span>
        <div class="ps-chips" id="ps-chips">
          <button
            v-for="minutes in card.snooze"
            :key="minutes"
            type="button"
            class="ps-chip"
            data-act="pa-snooze"
            :data-min="minutes"
            @click="snooze(minutes)"
          >
            {{ minutes }} 分钟
          </button>
        </div>
      </div>
      <div class="ps-foot ps-lock-only">
        <button type="button" class="ps-ghost" data-act="pa-cancel" @click="cancel">取消锁屏</button>
        <button type="button" class="btn btn-primary" data-act="pa-lock" @click="lockNow">现在锁屏</button>
      </div>
    </div>
  </div>
</template>
