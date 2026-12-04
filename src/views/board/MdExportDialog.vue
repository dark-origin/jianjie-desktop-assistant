<script setup lang="ts">
/**
 * Markdown 导出弹窗：渲染原型的 `#dlg-export`，只读展示导出文本。
 *
 * 文本由 `board-export` 生成；复制按钮先写系统剪贴板，再让命令给出提示条。
 */
import { ref, watch } from 'vue';

import { useBackdropClose } from '../../composables/useBackdropClose';

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 导出的 Markdown 文本。 */
  text: string;
}>();

const emit = defineEmits<{
  /** 请求关闭弹窗。 */
  close: [];
  /** 请求把文本写入剪贴板。 */
  copy: [text: string];
}>();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 只读文本域。 */
const textRef = ref<HTMLTextAreaElement | null>(null);

/** 点击遮罩（dialog 元素本身）即请求关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, () => emit('close'));

watch(
  () => props.open,
  (open) => {
    const dialog = dialogRef.value;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  },
  { flush: 'post' },
);

/** 剪贴板不可用时全选文本，让用户按 Ctrl+C 复制。 */
function selectAll(): void {
  textRef.value?.select();
}

defineExpose({ selectAll });
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-export"
    aria-labelledby="dlg-export-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-export-title">导出 Markdown</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body">
      <textarea ref="textRef" class="code-area" id="export-text" aria-label="Markdown 内容" readonly :value="text" />
    </div>
    <div class="dlg-foot">
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">关闭</button>
      <button type="button" class="btn btn-primary" data-act="export-copy" @click="emit('copy', text)">
        复制到剪贴板
      </button>
    </div>
  </dialog>
</template>
