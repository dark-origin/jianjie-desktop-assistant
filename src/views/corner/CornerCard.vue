<script setup lang="ts">
/**
 * 角落提醒卡：复用整屏页的同一张卡片，只把容器换成一个窄浮层。
 *
 * 卡片结构、按钮与文案全部由 {@link ReminderPageCard} 决定，本组件只负责顶条与
 * 视频缩略条这两处角落卡独有的部分，保证角落卡与整屏页看起来是同一套界面。
 */
import { computed } from 'vue';

import type { ReminderCardView } from '../../api/types';
import { useVideoModalStore } from '../../stores/useVideoModalStore';
import AppIcon from '../../components/AppIcon.vue';
import ReminderPageCard from '../pages/ReminderPageCard.vue';

const props = defineProps<{
  /** 卡片数据。 */
  corner: ReminderCardView;
}>();

const videoModal = useVideoModalStore();

/** 是否为弹窗提醒卡。 */
const isPopup = computed(() => props.corner.kind === 'popup');

/** 弹窗卡上的视频缩略条。 */
const videos = computed(() => (isPopup.value ? props.corner.videos : []));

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
  <div class="prealert" role="alertdialog" :aria-label="`${corner.flag} ${isPopup ? '提醒' : '预提醒'}`">
    <ReminderPageCard :card="corner">
      <template #media>
        <div class="pa-media">
          <img :src="corner.img" :alt="corner.alt" width="1280" height="853" />
          <span class="pa-flag">{{ corner.flag }}</span>
        </div>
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
      </template>
    </ReminderPageCard>
  </div>
</template>
