<script setup lang="ts">
/**
 * 角落浮层容器：按「弹窗位置」贴边，内部依次是角落提醒卡、提示条堆叠，视频弹窗独立一层。
 */
import { computed } from 'vue';

import { useSchedulerStore } from '../../stores/useSchedulerStore';
import { useShellStore } from '../../stores/useShellStore';
import CornerCard from './CornerCard.vue';
import ToastStack from './ToastStack.vue';
import VideoModal from './VideoModal.vue';

const shell = useShellStore();
const scheduler = useSchedulerStore();

/** 当前弹窗落点，来自已生效设置。 */
const position = computed(() => shell.state?.position ?? 'bottomRight');
/** 当前角落卡；同一时间只有一张。 */
const corner = computed(() => scheduler.corner);
</script>

<template>
  <div class="corner" id="corner" :data-pos="position" aria-live="polite">
    <div id="prealert-slot">
      <CornerCard v-if="corner && corner.open" :corner="corner" />
    </div>
    <ToastStack />
  </div>
  <VideoModal />
</template>
