<script setup lang="ts">
/**
 * 内容重命名弹窗：初始化显示旧名字，确认后交给父组件提交改名。
 *
 * 只做输入与校验展示，改名规则（清洗文件名、改物理文件）全部在 Rust；
 * 提交成功后父组件会刷新列表。
 */
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue';

import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useBackdropClose } from '../../composables/useBackdropClose';

const props = defineProps<{
  /** 当前名字，作为输入框初始值与改名基准。 */
  current: string;
  /** 条目标题，显示在弹窗说明里。 */
  title: string;
}>();

const emit = defineEmits<{
  /** 关闭弹窗。 */
  close: [];
  /** 提交新名字；父组件负责调用 `lib-rename`。 */
  submit: [value: string];
}>();

/** 输入框内容，初始化为旧名字。 */
const draft = ref(props.current);
/** 输入框 DOM 引用。 */
const inputEl = ref<HTMLInputElement | null>(null);
/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 名称为空时的行内提示。 */
const error = ref('');

/** 点击遮罩即关闭。 */
useBackdropClose(dialogRef, () => emit('close'));

let stopEscape: (() => void) | null = null;

onMounted(async () => {
  dialogRef.value?.showModal();
  await nextTick();
  inputEl.value?.focus();
  inputEl.value?.select();
  stopEscape = registerEscape(ESCAPE_PRIORITIES.confirm, () => {
    emit('close');
    return true;
  });
});

onBeforeUnmount(() => {
  stopEscape?.();
  stopEscape = null;
});

/** 提交新名字：空名字只提示，不关闭弹窗。 */
function submit(): void {
  const value = draft.value.trim();
  if (!value) {
    error.value = '名称不能为空';
    inputEl.value?.focus();
    return;
  }
  emit('submit', value);
}
</script>

<template>
  <dialog ref="dialogRef" class="dialog lib-rename" aria-labelledby="lib-rename-title" @cancel.prevent="emit('close')">
    <div class="dlg-head">
      <h2 id="lib-rename-title">重命名</h2>
      <button type="button" class="icon-btn" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body">
      <div class="field">
        <label for="lib-rename-input">新名称</label>
        <input
          id="lib-rename-input"
          ref="inputEl"
          v-model="draft"
          class="input"
          type="text"
          :placeholder="current"
          @keydown.enter.prevent="submit"
        />
        <p class="hint">当前名称：{{ title }}</p>
        <p v-if="error" class="lib-rename-error" role="alert">{{ error }}</p>
      </div>
    </div>
    <div class="dlg-foot">
      <div class="grow" />
      <button type="button" class="btn btn-quiet" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" @click="submit">确定</button>
    </div>
  </dialog>
</template>
