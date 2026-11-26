<script setup lang="ts">
/**
 * 新增分组弹窗：渲染原型的 `#dlg-lane`，输入名称并选一个主题色。
 *
 * 名称校验与分组创建由 `lane-create` 命令完成；名称为空时父组件保持弹窗打开。
 */
import { nextTick, ref, watch } from 'vue';

import { LANE_COLORS } from '../../api/contract';
import { useBackdropClose } from '../../composables/useBackdropClose';

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 默认配色。 */
  defaultColor: string;
}>();

const emit = defineEmits<{
  /** 请求关闭弹窗。 */
  close: [];
  /** 提交名称与配色。 */
  create: [payload: { name: string; color: string }];
}>();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 名称输入框。 */
const nameRef = ref<HTMLInputElement | null>(null);
/** 编辑中的名称。 */
const name = ref('');
/** 选中的配色。 */
const color = ref<string>(LANE_COLORS[0]);

/** 点击遮罩（dialog 元素本身）即请求关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, () => emit('close'));

watch(
  () => props.open,
  async (open) => {
    const dialog = dialogRef.value;
    if (!dialog) return;
    if (open) {
      name.value = '';
      color.value = props.defaultColor;
      if (!dialog.open) dialog.showModal();
      await nextTick();
      nameRef.value?.focus();
    } else if (dialog.open) {
      dialog.close();
    }
  },
  { flush: 'post' },
);

/** 名称输入框获得焦点；创建失败时父组件调用。 */
function focusName(): void {
  nameRef.value?.focus();
}

/**
 * 回车直接创建分组，与原型一致。
 *
 * @param event 键盘事件。
 */
function onEnter(event: KeyboardEvent): void {
  if (event.key === 'Enter') {
    event.preventDefault();
    emit('create', { name: name.value, color: color.value });
  }
}

defineExpose({ focusName });
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-lane"
    aria-labelledby="dlg-lane-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-lane-title">新增分组</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body">
      <div class="field">
        <label for="lane-name">分组名称</label>
        <input
          ref="nameRef"
          id="lane-name"
          v-model="name"
          class="input"
          type="text"
          maxlength="24"
          placeholder="例如：写作、学习、家务"
          autocomplete="off"
          @keydown="onEnter"
        />
      </div>
      <div class="field">
        <span class="hint">配色</span>
        <div class="swatches" id="lane-colors">
          <button
            v-for="swatch in LANE_COLORS"
            :key="swatch"
            type="button"
            class="swatch"
            data-act="lane-color"
            :data-color="swatch"
            :style="{ background: swatch }"
            :aria-pressed="color === swatch ? 'true' : 'false'"
            :aria-label="`配色 ${swatch}`"
            @click="color = swatch"
          />
        </div>
      </div>
    </div>
    <div class="dlg-foot">
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" data-act="lane-create" @click="emit('create', { name, color })">
        创建分组
      </button>
    </div>
  </dialog>
</template>
