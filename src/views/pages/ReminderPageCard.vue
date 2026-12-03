<script setup lang="ts">
/**
 * 提醒页卡片：弹窗提醒与锁屏预提醒共用同一套外观。
 *
 * 顶栏是简颉标志、类型与关闭叉，下面是分类说明、标题与正文；锁屏预提醒再多一段
 * 大倒计时、稍后选项与「取消锁屏 / 现在锁屏」，弹窗提醒则在底部显示当前时间、
 * 自动收起说明与「知道了」。整屏页与角落卡共用这套结构，只有容器尺寸不同。
 */
import { computed, onUnmounted, ref } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';

const props = defineProps<{
  /** 当前要展示的卡片数据。 */
  card: ReminderCardView;
  /** 是否整屏形态；角落卡隐藏当前时间与顶部返回。 */
  fullscreen?: boolean;
}>();

const session = useSessionStore();

/** 是否为锁屏预提醒卡。 */
const isPrelock = computed(() => props.card.kind === 'lock');
/** 类型文字，与角落卡保持同一套文案。 */
const kindText = computed(() => (isPrelock.value ? '锁屏预提醒' : '弹窗提醒'));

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

/** 卡片右下角的当前时间；只有整屏弹窗卡显示。 */
const clock = ref(formatClock());

const clockTimer = setInterval(() => {
  clock.value = formatClock();
}, CLOCK_REFRESH_MS);

onUnmounted(() => {
  clearInterval(clockTimer);
});

/** 距离进入健康锁屏的剩余秒数，由会话层下发。 */
const remaining = computed(() => Math.max(0, Math.round(props.card.countdownSec)));

/**
 * 把秒数格式化成 `mm:ss`。
 *
 * @param totalSeconds 剩余秒数。
 * @returns `mm:ss` 文本。
 */
function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/**
 * 把秒数格式化成「3 分 20 秒」，与预提醒信息里的剩余时间一致。
 *
 * @param totalSeconds 剩余秒数。
 * @returns 「N 秒」「N 分钟」或「N 分 M 秒」。
 */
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
/** 预提醒信息：按当前剩余时间替换 `{remaining}`；弹窗卡直接显示正文。 */
const bodyText = computed(() =>
  isPrelock.value
    ? (props.card.preBody || props.card.text).replace(/\{remaining\}/g, fmtSpan(remaining.value))
    : props.card.text,
);

/** 自动收起说明：停留时长为 0 表示一直留着。 */
const holdText = computed(() =>
  props.card.holdSec > 0 ? `${props.card.countdownSec} 秒后自动收起` : '不自动收起',
);

/**
 * 点稍后选项：交给会话层重排下次触发并收起页面。
 *
 * @param minutes 稍后多少分钟。
 */
function snooze(minutes: number): void {
  void session.dispatch('session_snooze', { minutes });
}

/** 收起卡片：交给会话层决定提醒接下来怎么走。 */
function dismiss(): void {
  void session.dispatch('session_dismiss');
}

/** 取消本次锁屏。 */
function cancel(): void {
  void session.dispatch('session_cancel_lock');
}

/** 直接进入正式锁屏。 */
function lockNow(): void {
  void session.dispatch('session_lock_now');
}
</script>

<template>
  <div
    class="ps-card"
    id="ps-card"
    :data-pos="card.position"
    :data-variant="isPrelock ? 'prelock' : 'popup'"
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
      <header class="ps-head">
        <span class="ps-brand-mark" aria-hidden="true">简</span>
        <strong class="ps-brand-name">简颉</strong>
        <span class="ps-brand-kind">{{ kindText }}</span>
        <div class="grow" />
        <span v-if="card.flag" class="ps-brand-flag">{{ card.flag }}</span>
      </header>
      <slot name="media" />
      <p class="ps-kicker" id="ps-kicker">{{ card.kicker }}</p>
      <h2 class="ps-title" id="ps-title">{{ card.title }}</h2>
      <div class="ps-text" id="ps-text">{{ bodyText }}</div>
      <template v-if="isPrelock">
        <div class="ps-count">
          <b id="ps-count-num" :class="{ 'is-urgent': urgent }">{{ countText }}</b>
          <span>后进入健康锁屏</span>
        </div>
        <div class="ps-snooze">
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
        <div class="ps-foot">
          <button type="button" class="ps-ghost" data-act="pa-cancel" @click="cancel">取消锁屏</button>
          <button type="button" class="btn btn-primary" data-act="pa-lock" @click="lockNow">现在锁屏</button>
        </div>
      </template>
      <div v-else class="ps-foot">
        <span v-if="fullscreen" class="ps-time" id="ps-time">{{ clock }}</span>
        <span class="ps-hold" id="ps-hold">{{ holdText }}</span>
        <button type="button" class="btn btn-primary" data-act="page-back" @click="dismiss">知道了</button>
      </div>
    </div>
  </div>
</template>
