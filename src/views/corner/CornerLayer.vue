<script setup lang="ts">
/**
 * 角落浮层容器：按会话卡片自带的落点贴边，内部只放当前卡片，
 * 提示条与视频弹窗各自独立一层，与角落卡并列挂在本组件根下。
 */
import { computed } from 'vue';

import { useSessionStore } from '../../stores/useSessionStore';
import CornerCard from './CornerCard.vue';
import ToastStack from './ToastStack.vue';
import VideoModal from './VideoModal.vue';

const session = useSessionStore();

/** 当前弹窗落点，由后端随卡片下发。 */
const position = computed(() => session.state?.card?.position ?? 'bottomRight');
/** 当前卡片；只在角落形态下渲染，整屏页由自己的窗口负责。 */
const card = computed(() =>
  session.state && session.state.kind !== 'none' && session.state.form === 'corner'
    ? session.state.card
    : null,
);
</script>

<template>
  <div class="corner" id="corner" :data-pos="position" aria-live="polite">
    <div id="prealert-slot">
      <CornerCard v-if="card" :corner="card" />
    </div>
    <ToastStack />
  </div>
  <VideoModal />
</template>
