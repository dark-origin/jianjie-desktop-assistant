<script setup lang="ts">
/**
 * Markdown 导入弹窗：渲染原型的 `#dlg-md`。
 *
 * 粘贴文本、选择覆盖或追加，点「导入」交给 `md-import-run`；解析与提示条由 Mock 完成。
 */
import { ref, watch } from 'vue';

import { useBackdropClose } from '../../composables/useBackdropClose';

/** 导入方式。 */
type ImportMode = 'replace' | 'append';

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 当前导入方式。 */
  mode: ImportMode;
}>();

const emit = defineEmits<{
  /** 请求关闭弹窗。 */
  close: [];
  /** 切换导入方式。 */
  modeChange: [mode: ImportMode];
  /** 执行导入。 */
  submit: [payload: { text: string; mode: ImportMode }];
}>();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 粘贴的 Markdown 文本。 */
const text = ref('');

/** 点击遮罩（dialog 元素本身）即请求关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, () => emit('close'));

watch(
  () => props.open,
  (open) => {
    const dialog = dialogRef.value;
    if (!dialog) return;
    if (open) {
      text.value = '';
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) {
      dialog.close();
    }
  },
  { flush: 'post' },
);
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-md"
    aria-labelledby="dlg-md-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-md-title">导入 Markdown</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body">
      <p class="hint">粘贴与导出同格式的文本：<code>## 分组名</code> 开头，任务写成 <code>- [ ] 内容</code> 或直接写 <code>- 内容</code>（视为未完成），缩进两格为下一级，最多三级。没有分组标题时会归入「导入的分组」。</p>
      <textarea
        id="md-import-text"
        v-model="text"
        class="code-area"
        aria-label="待导入的 Markdown 内容"
        placeholder="## 今天&#10;- [ ] 写方案&#10;  - [x] 列提纲&#10;    - [ ] 补两个例子"
      />
      <div class="seg" role="group" aria-label="导入方式" id="md-mode">
        <button
          type="button"
          data-act="md-mode"
          data-mode="replace"
          :aria-pressed="mode === 'replace' ? 'true' : 'false'"
          @click="emit('modeChange', 'replace')"
        >
          覆盖当前看板
        </button>
        <button
          type="button"
          data-act="md-mode"
          data-mode="append"
          :aria-pressed="mode === 'append' ? 'true' : 'false'"
          @click="emit('modeChange', 'append')"
        >
          追加为分组
        </button>
      </div>
    </div>
    <div class="dlg-foot">
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" data-act="md-import-run" @click="emit('submit', { text, mode })">
        导入
      </button>
    </div>
  </dialog>
</template>
