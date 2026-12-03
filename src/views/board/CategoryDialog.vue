<script setup lang="ts">
/**
 * 类别管理弹窗：改名、配色、排序、新增与删除（需求 09 的 R09-22/R09-23）。
 *
 * 草稿行由后端命令持有（`category-open` 拉取，逐条命令回传），本组件只渲染与转发；
 * 删除类别前先经父组件确认，其下分组会回落「未分类」。
 */
import { ref, watch } from 'vue';

import { LANE_COLORS } from '../../api/contract';
import AppIcon from '../../components/AppIcon.vue';
import { useBackdropClose } from '../../composables/useBackdropClose';
import type { CategoryRow } from './dialogTypes';

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 草稿行。 */
  rows: CategoryRow[];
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
    id="dlg-category"
    aria-labelledby="dlg-category-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-category-title">类别管理</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body" id="category-body">
      <p v-if="rows.length === 0" class="category-empty">还没有类别。新增一个，把分组归到一起。</p>
      <div v-for="(row, index) in rows" :key="row.id" class="group-row" :data-cid="row.id">
        <input
          class="input"
          :value="row.name"
          data-act="category-name"
          :data-index="index"
          aria-label="类别名称"
          @input="emit('rename', index, ($event.target as HTMLInputElement).value)"
        />
        <div class="swatches">
          <button
            v-for="swatch in LANE_COLORS"
            :key="swatch"
            type="button"
            class="swatch"
            data-act="category-color"
            :data-index="index"
            :data-color="swatch"
            :style="{ background: swatch }"
            :aria-pressed="row.color === swatch ? 'true' : 'false'"
            :aria-label="`配色 ${swatch}`"
            @click="emit('color', index, swatch)"
          />
        </div>
        <span class="row-ctrl">
          <button type="button" class="icon-btn" data-act="category-up" :data-index="index" aria-label="上移" :disabled="index === 0" @click="emit('up', index)">
            <AppIcon name="chevron" :size="13" />
          </button>
          <button type="button" class="icon-btn" data-act="category-down" :data-index="index" aria-label="下移" :disabled="index === rows.length - 1" @click="emit('down', index)">
            <AppIcon name="chevron" :size="13" />
          </button>
        </span>
        <button type="button" class="icon-btn" data-act="category-del" :data-index="index" :aria-label="`删除类别${row.name}`" @click="emit('remove', index)">
          <AppIcon name="trash" :size="13" />
        </button>
      </div>
    </div>
    <div class="dlg-foot">
      <button type="button" class="btn btn-ghost btn-sm" data-act="category-add" @click="emit('add')">＋ 新增类别</button>
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" data-act="category-save" @click="emit('save')">保存</button>
    </div>
  </dialog>
</template>

<style scoped>
.category-empty {
  margin: 0;
  padding: 12px 4px;
  font-size: 13px;
  color: var(--text-dim, #888);
}
</style>
