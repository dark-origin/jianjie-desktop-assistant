<script setup lang="ts">
/**
 * 应用级确认框：渲染原型的 `#dlg-confirm`，由 `useConfirm()` 驱动。
 *
 * 打开用原生 `showModal()`，关闭用 `close()`；Esc 走 dialog 的 `cancel`
 * 事件并按「取消」处理，避免浏览器直接关闭却不通知等待中的调用方。
 */
import { ref, watch } from 'vue';

import { useConfirm } from '../composables/useConfirm';

const { state, settle } = useConfirm();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);

watch(
  () => state.open,
  (open) => {
    const dialog = dialogRef.value;
    if (!dialog) return;

    if (open && !dialog.open) {
      dialog.showModal();
      return;
    }
    if (!open && dialog.open) dialog.close();
  },
  { flush: 'post' },
);
</script>

<template>
  <dialog ref="dialogRef" class="dialog" id="dlg-confirm" aria-labelledby="c-title" @cancel.prevent="settle(false)">
    <div class="dlg-head"><h2 id="c-title">{{ state.title }}</h2></div>
    <div class="dlg-body"><p class="hint" id="c-body">{{ state.body }}</p></div>
    <div class="dlg-foot">
      <div class="grow"></div>
      <button class="btn btn-quiet" data-act="confirm-no" @click="settle(false)">取消</button>
      <button
        class="btn"
        :class="state.danger ? 'btn-danger' : 'btn-primary'"
        id="c-yes"
        data-act="confirm-yes"
        @click="settle(true)"
      >
        {{ state.okLabel }}
      </button>
    </div>
  </dialog>
</template>

<style scoped>
#c-body {
  font-size: 13px;
}
</style>
