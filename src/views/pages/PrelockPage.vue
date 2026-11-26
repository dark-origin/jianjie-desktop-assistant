<script setup lang="ts">
/**
 * 预提醒页卡片：锁屏前的倒计时、稍后选项与「取消锁屏 / 现在锁屏」两个按钮。
 *
 * 倒计时数字由会话层每秒下发，本组件只负责显示：剩 5 秒及更少时数字转警示色，
 * 预提醒信息里的 `{remaining}` 与倒计时同步刷新（修需求 07:298）。归零后由会话层
 * 自己切到健康锁屏，这里不发命令。
 */
import { computed } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';

const props = defineProps<{
  /** 预提醒页卡片数据。 */
  card: ReminderCardView;
}>();

const session = useSessionStore();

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
/** 预提醒信息：按当前剩余时间替换 `{remaining}`。 */
const bodyText = computed(() =>
  (props.card.preBody || props.card.text).replace(/\{remaining\}/g, fmtSpan(remaining.value)),
);

/**
 * 点稍后选项：交给会话层重排下次触发并收起页面。
 *
 * @param minutes 稍后多少分钟。
 */
function snooze(minutes: number): void {
  void session.dispatch('session_snooze', { minutes });
}

/** 只收起卡片：提醒规则不变。 */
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
    data-variant="prelock"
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
