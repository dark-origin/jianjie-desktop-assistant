<script setup lang="ts">
/**
 * 整屏提醒页容器：透明底、左上角返回与位置标签、居中或贴边的卡片。
 *
 * 页面状态全部读 `useSchedulerStore`；关闭走 `page-back`，Esc 与点卡片外空白
 * 也归这里处理，卡片内容由弹窗页 / 预提醒页两个子组件按形态渲染。
 */
import { computed, onMounted, onUnmounted } from 'vue';

import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSchedulerStore } from '../../stores/useSchedulerStore';
import PopupPage from './PopupPage.vue';
import PrelockPage from './PrelockPage.vue';

const store = useSchedulerStore();

/** 当前页面视图。 */
const page = computed(() => store.state);
/** 卡片数据；关闭时为 `null`。 */
const card = computed(() => page.value?.card ?? null);
/** 是否显示：页面打开且卡片数据就绪。 */
const open = computed(() => Boolean(page.value?.open && card.value));
/** 页面形态，决定渲染哪张卡片。 */
const variant = computed(() => page.value?.variant ?? 'popup');
/** 左上角标签：页面形态 + 占位位置名。 */
const tagText = computed(() => {
  const label = card.value?.positionLabel ?? '';
  return `${variant.value === 'prelock' ? '预提醒页面' : '弹窗页面'} · ${label}`;
});
/** 无障碍名称。 */
const ariaLabel = computed(() => (variant.value === 'prelock' ? '预提醒页面' : '弹窗页面'));

/** 关闭页面：只关页面，不改提醒规则。 */
function back(): void {
  void store.dispatch('page-back');
}

let stopEscape: (() => void) | null = null;

onMounted(() => {
  stopEscape = registerEscape(ESCAPE_PRIORITIES.pageScene, () => {
    if (!open.value) return false;
    back();
    return true;
  });
});

onUnmounted(() => {
  stopEscape?.();
});
</script>

<template>
  <figure
    class="page-scene"
    id="page-scene"
    :hidden="!open"
    :aria-label="ariaLabel"
    @click.self="back"
  >
    <div class="ps-top">
      <button type="button" class="ps-back" data-act="page-back" aria-label="返回设置中心" @click="back">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M15 5l-7 7 7 7" />
        </svg>
        返回设置
      </button>
      <span class="ps-tag" id="ps-tag">{{ tagText }}</span>
    </div>
    <PopupPage v-if="open && card && variant === 'popup'" :card="card" @close="back" />
    <PrelockPage v-else-if="open && card" :card="card" @close="back" />
  </figure>
</template>
