<script setup lang="ts">
/**
 * 完成层：正式休息显示已休息时长并 15 秒自动关闭，预览层只显示「预览结束」。
 *
 * 自动关闭的倒计时由 Mock 推进（`autoCloseLeft`），这里只显示与提供返回按钮。
 */
import { computed } from 'vue';

import { usePlayerStore } from '../../stores/usePlayerStore';
import { useSessionStore } from '../../stores/useSessionStore';

const store = usePlayerStore();
const session = useSessionStore();

/** 播放器视图。 */
const view = computed(() => store.state);

/** 关闭锁屏，回到工作现场。 */
function back(): void {
  void session.dispatch('session_lock_exit');
}
</script>

<template>
  <div v-if="view && view.complete" class="p-complete" id="p-complete">
    <div class="pc-card">
      <div class="pc-badge" aria-hidden="true">
        <svg class="od-icon" style="--od-icon-size: 22px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12.5l5 5L20 6.5" /></svg>
      </div>
      <h2 id="pc-title">{{ view.completeTitle }}</h2>
      <p id="pc-text">{{ view.completeText }}</p>
      <button class="btn" data-act="player-exit" id="pc-btn" @click="back">{{ view.preview ? '退出预览' : '返回工作' }}</button>
      <p v-if="view.autoCloseLeft > 0" class="pc-auto" id="pc-auto">{{ view.autoCloseLeft }} 秒后自动关闭</p>
    </div>
  </div>
</template>
