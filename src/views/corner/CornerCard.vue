<script setup lang="ts">
/**
 * 角落提醒卡：锁屏预提醒与弹窗提醒两种形态共用一张卡。
 *
 * 顶条是简颉标志、类型与关闭叉；中间是封面与视频缩略条（仅弹窗卡）；
 * 文字区依次是分类说明、标题、正文；锁屏卡另有大倒计时、稍后选项与两个按钮。
 * 倒计时、文案、可选项全部读会话视图下发的卡片数据，本组件只做显示与转发动作。
 */
import { computed } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';
import { useVideoModalStore } from '../../stores/useVideoModalStore';
import AppIcon from '../../components/AppIcon.vue';

const props = defineProps<{
  /** 卡片数据。 */
  corner: ReminderCardView;
}>();

const session = useSessionStore();
const videoModal = useVideoModalStore();

/** 是否为弹窗提醒卡。 */
const isPopup = computed(() => props.corner.kind === 'popup');
/** 类型文字。 */
const kindText = computed(() => (isPopup.value ? '弹窗提醒' : '锁屏预提醒'));
/** 大倒计时（仅锁屏卡），`mm:ss`。 */
const countText = computed(() => {
  const seconds = Math.max(0, Math.round(props.corner.countdownSec));
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
});
/** 倒计时剩 5 秒及更少时转警示色。 */
const urgent = computed(() => props.corner.countdownSec > 0 && props.corner.countdownSec <= 5);
/** 自动收起说明（仅弹窗卡）。 */
const holdText = computed(() =>
  props.corner.countdownSec > 0 ? `${props.corner.countdownSec} 秒后自动收起` : '不自动收起',
);
/** 弹窗卡上的视频缩略条。 */
const videos = computed(() => (isPopup.value ? props.corner.videos : []));

/**
 * 转发一条会话命令；状态只由会话事件更新。
 *
 * @param name 会话命令 id。
 * @param extra 追加的命令入参。
 */
function act(name: string, extra: Record<string, unknown> = {}): void {
  void session.dispatch(name, extra);
}

/**
 * 点缩略条：打开视频弹窗。
 *
 * @param id 内容库条目 id。
 */
function openVideo(id: string): void {
  void videoModal.dispatch('video-open', { id });
}
</script>

<template>
  <div
    class="prealert"
    role="alertdialog"
    :aria-label="`${corner.flag} ${isPopup ? '提醒' : '预提醒'}`"
  >
    <div class="pa-top">
      <span class="app-mark" aria-hidden="true">简</span>
      <strong class="pa-app">简颉</strong>
      <span class="pa-kind">{{ kindText }}</span>
      <div class="grow" />
      <button type="button" class="icon-btn pa-close" data-act="pa-close" aria-label="关闭" title="关闭" @click="act('session_dismiss')">
        <AppIcon name="close" :size="12" />
      </button>
    </div>
    <div class="pa-media">
      <img :src="corner.img" :alt="corner.alt" width="1280" height="853" />
      <span class="pa-flag">{{ corner.flag }}</span>
      <div v-if="videos.length" class="pa-reel" aria-label="视频轮播">
        <button
          v-for="video in videos"
          :key="video.id"
          type="button"
          class="pa-video"
          data-act="video-open"
          :data-id="video.id"
          :aria-label="`播放 ${video.title}`"
          :title="video.title"
          @click="openVideo(video.id)"
        >
          <img :src="video.cover" alt="" width="1280" height="853" loading="lazy" />
          <span class="pa-vplay" aria-hidden="true"><AppIcon name="play" :size="9" /></span>
        </button>
      </div>
    </div>
    <div class="pa-body">
      <p class="pa-kicker">{{ corner.kicker }}</p>
      <h3 class="pa-title">{{ corner.title }}</h3>
      <div class="pa-text" id="pa-text">{{ corner.text }}</div>
      <div v-if="!isPopup" class="pa-count">
        <strong id="pa-count" :class="{ 'is-urgent': urgent }">{{ countText }}</strong>
        <span>后进入健康锁屏</span>
      </div>
    </div>
    <div v-if="!isPopup" class="pa-snooze">
      <span>稍后提醒</span>
      <div class="pa-chips">
        <button
          v-for="minutes in corner.snooze"
          :key="minutes"
          type="button"
          class="pa-chip"
          data-act="pa-snooze"
          :data-min="minutes"
          @click="act('session_snooze', { minutes })"
        >
          {{ minutes }} 分钟
        </button>
      </div>
    </div>
    <div class="pa-actions">
      <template v-if="isPopup">
        <span class="pa-hold" id="pa-hold">{{ holdText }}</span>
        <button type="button" class="btn btn-primary btn-sm" data-act="pa-close" @click="act('session_dismiss')">知道了</button>
      </template>
      <template v-else>
        <button type="button" class="btn btn-ghost btn-sm" data-act="pa-cancel" @click="act('session_cancel_lock')">取消锁屏</button>
        <button type="button" class="btn btn-primary btn-sm" data-act="pa-lock" @click="act('session_lock_now')">现在锁屏</button>
      </template>
    </div>
  </div>
</template>
