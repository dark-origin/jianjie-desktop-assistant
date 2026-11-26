<script setup lang="ts">
/**
 * 任务详情弹窗：编辑任务标题，并提供添加子任务与删除入口。
 *
 * 结构与原型 `#dlg-today` 完全一致，供今日任务窗口与模板编辑复用。
 * 组件只负责收集标题输入与按钮意图，校验、写入与关闭时机由调用方决定。
 */
import { nextTick, ref, watch } from 'vue';

import { useBackdropClose } from '../composables/useBackdropClose';
import AppIcon from './AppIcon.vue';

const props = defineProps<{
  /** 是否打开；父组件切换即触发 `showModal()` / `close()`。 */
  open: boolean;
  /** 打开时填入标题框的初始文本。 */
  title: string;
  /** 弹窗标题，默认「任务详情」；模板条目编辑时传「编辑模板任务」。 */
  heading?: string;
}>();

const emit = defineEmits<{
  /** 请求保存，参数为去掉首尾空白的标题。 */
  save: [title: string];
  /** 请求删除当前任务。 */
  delete: [];
  /** 请求添加子任务。 */
  child: [];
  /** 请求关闭弹窗。 */
  close: [];
}>();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 标题输入框，打开时聚焦并全选。 */
const titleRef = ref<HTMLTextAreaElement | null>(null);

/** 点击遮罩（dialog 元素本身）即请求关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, () => emit('close'));

/** 打开时同步标题并聚焦；关闭时收起原生 dialog。 */
async function syncOpen(open: boolean): Promise<void> {
  const dialog = dialogRef.value;
  if (!dialog) return;

  if (!open) {
    if (dialog.open) dialog.close();
    return;
  }

  if (!dialog.open) dialog.showModal();
  await nextTick();
  if (titleRef.value) {
    titleRef.value.value = props.title;
    titleRef.value.focus();
    titleRef.value.select();
  }
}

watch(() => props.open, syncOpen, { flush: 'post' });

/** 保存按钮：把标题交给父组件，是否关闭由父组件决定。 */
function onSave(): void {
  emit('save', (titleRef.value?.value ?? '').trim());
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-today"
    aria-labelledby="dlg-today-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-today-title">{{ heading ?? '任务详情' }}</h2>
      <button class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <AppIcon name="close" :size="12" :stroke-width="1.9" />
      </button>
    </div>
    <div class="dlg-body">
      <div class="field">
        <label for="td-title">任务标题</label>
        <textarea
          ref="titleRef"
          class="textarea"
          id="td-title"
          rows="4"
          placeholder="一行一件事，可以换行分几段"
        ></textarea>
      </div>
      <p class="hint">层级调整会带着子任务一起移动；删除任务会同时删除它的子任务。</p>
    </div>
    <div class="dlg-foot">
      <button class="btn btn-ghost btn-sm" data-act="today-child" @click="emit('child')">添加子任务</button>
      <button class="btn btn-danger btn-sm" data-act="today-task-delete" id="td-delete" @click="emit('delete')">
        删除任务
      </button>
      <div class="grow"></div>
      <button class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button class="btn btn-primary" data-act="today-task-save" @click="onSave">保存</button>
    </div>
  </dialog>
</template>
