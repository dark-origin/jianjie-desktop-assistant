<script setup lang="ts">
/**
 * 分组管理弹窗：渲染原型的 `#dlg-group`。
 *
 * 草稿行由 Mock 持有（`group-open` 拉取，增删改命令逐条回传），本组件只渲染与转发；
 * 删除分组要先经父组件的确认框。
 */
import { ref, watch } from 'vue';

import { LANE_COLORS } from '../../api/contract';
import AppIcon from '../../components/AppIcon.vue';
import { useBackdropClose } from '../../composables/useBackdropClose';
import type { GroupRow } from './dialogTypes';

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 草稿行。 */
  rows: GroupRow[];
}>();

const emit = defineEmits<{
  /** 请求关闭弹窗。 */
  close: [];
  /** 新增一行草稿。 */
  add: [];
  /** 上移一行。 */
  up: [index: number];
  /** 下移一行。 */
  down: [index: number];
  /** 更换配色。 */
  color: [index: number, color: string];
  /** 修改名称。 */
  rename: [index: number, name: string];
  /** 删除一行。 */
  remove: [index: number];
  /** 保存。 */
  save: [];
}>();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);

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
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-group"
    aria-labelledby="dlg-group-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-group-title">分组管理</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body" id="group-body">
      <div v-for="(row, index) in rows" :key="row.id" class="group-row" :data-gid="row.id">
        <input
          class="input"
          :value="row.name"
          data-act="group-name"
          :data-index="index"
          maxlength="24"
          aria-label="分组名称"
          @input="emit('rename', index, ($event.target as HTMLInputElement).value)"
        />
        <div class="swatches">
          <button
            v-for="swatch in LANE_COLORS"
            :key="swatch"
            type="button"
            class="swatch"
            data-act="group-color"
            :data-index="index"
            :data-color="swatch"
            :style="{ background: swatch }"
            :aria-pressed="row.color === swatch ? 'true' : 'false'"
            :aria-label="`配色 ${swatch}`"
            @click="emit('color', index, swatch)"
          />
        </div>
        <span class="row-ctrl">
          <button type="button" class="icon-btn" data-act="group-up" :data-index="index" aria-label="上移" :disabled="index === 0" @click="emit('up', index)">
            <AppIcon name="chevron" :size="13" />
          </button>
          <button type="button" class="icon-btn" data-act="group-down" :data-index="index" aria-label="下移" :disabled="index === rows.length - 1" @click="emit('down', index)">
            <AppIcon name="chevron" :size="13" />
          </button>
        </span>
        <button type="button" class="icon-btn" data-act="group-del" :data-index="index" :aria-label="`删除分组${row.name}`" @click="emit('remove', index)">
          <AppIcon name="trash" :size="13" />
        </button>
      </div>
    </div>
    <div class="dlg-foot">
      <button type="button" class="btn btn-ghost btn-sm" data-act="group-add" @click="emit('add')">＋ 新增分组</button>
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" data-act="group-save" @click="emit('save')">保存</button>
    </div>
  </dialog>
</template>
