<script setup lang="ts">
/**
 * 追加模板弹窗。
 *
 * 界面归今日任务窗口所有，数据命令属于模板模块（`tpl-append-*`）。模板列表、条目、
 * 勾选与计数全部来自 `useTemplatesStore` 的 `appendState`，本组件只把点击交给 store
 * 的追加方法，不再直接调用命令通道。
 */
import { computed, nextTick, ref, watch } from 'vue';

import AppIcon from '../../components/AppIcon.vue';
import { useBackdropClose } from '../../composables/useBackdropClose';
import { useTemplatesStore } from '../../stores/useTemplatesStore';

const props = defineProps<{
  /** 是否打开；由父组件双向绑定。 */
  open: boolean;
}>();

const emit = defineEmits<{
  /** 请求同步打开状态。 */
  'update:open': [value: boolean];
  /** 追加成功，父组件据此刷新今日清单。 */
  appended: [];
}>();

const store = useTemplatesStore();

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 模板列表，用于渲染顶部模板按钮。 */
const templates = computed(() => store.state?.templates ?? []);
/** 追加视图，含条目、勾选状态与计数文案。 */
const append = computed(() => store.appendState);

/** 关闭弹窗、清空弹窗视图并同步父组件。 */
function close(): void {
  store.closeAppend();
  emit('update:open', false);
}

/** 点击遮罩（dialog 元素本身）即关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, close);

/** 选一个模板，勾选状态由 Mock 重新按「今日已有」计算。 */
function selectTemplate(id: string): void {
  void store.selectAppend(id);
}

/** 勾选或取消一条模板条目；今日已有的条目由 Mock 忽略。 */
function toggleItem(itemId: string): void {
  void store.appendToggle(itemId);
}

/** 全选可追加条目。 */
function selectAll(): void {
  void store.appendAll();
}

/** 全不选。 */
function selectNone(): void {
  void store.appendNone();
}

/** 执行追加；成功后关闭并通知父组件刷新今日清单。 */
async function applyAppend(): Promise<void> {
  const ok = await store.appendApply();
  if (!ok) return;
  emit('appended');
  close();
}

/** 同步原生 dialog 的打开状态，并在打开时由 store 拉取数据。 */
async function syncOpen(open: boolean): Promise<void> {
  const dialog = dialogRef.value;
  if (!dialog) return;
  if (!open) {
    if (dialog.open) dialog.close();
    return;
  }
  if (!dialog.open) dialog.showModal();
  await nextTick();
  await store.openAppend();
}

watch(() => props.open, syncOpen, { flush: 'post' });
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-tpl-append"
    aria-labelledby="dlg-tpl-append-title"
    @cancel.prevent="close"
  >
    <div class="dlg-head">
      <h2 id="dlg-tpl-append-title">追加模板</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="close">
        <AppIcon name="close" :size="12" :stroke-width="1.9" />
      </button>
    </div>
    <div class="dlg-body">
      <div class="field">
        <span class="hint">选一个模板，勾选要追加到今日的条目</span>
        <div class="tp-tpls" id="tpl-append-tpls">
          <button
            v-for="template in templates"
            :key="template.id"
            type="button"
            class="tp-tpl"
            data-act="tpl-append-tpl"
            :data-id="template.id"
            :aria-pressed="append?.templateId === template.id ? 'true' : 'false'"
            @click="selectTemplate(template.id)"
          >
            {{ template.name }}
          </button>
        </div>
      </div>
      <div class="tp-bar">
        <span class="hint" id="tpl-append-count">{{ append?.countText ?? '已选 0 / 0' }}</span>
        <div class="grow"></div>
        <button type="button" class="btn btn-quiet btn-sm" data-act="tpl-append-all" @click="selectAll">
          全选
        </button>
        <button type="button" class="btn btn-quiet btn-sm" data-act="tpl-append-none" @click="selectNone">
          全不选
        </button>
      </div>
      <div class="tp-list" id="tpl-append-list">
        <template v-if="append && append.items.length > 0">
          <button
            v-for="item in append.items"
            :key="item.itemId"
            type="button"
            class="tp-item"
            :class="{ 'is-dup': item.inToday }"
            data-act="tpl-append-toggle"
            :data-id="item.itemId"
            :data-level="item.level"
            :aria-pressed="!item.inToday && append.checkedIds.includes(item.itemId)"
            :aria-disabled="item.inToday"
            @click="toggleItem(item.itemId)"
          >
            <span class="tp-box"><AppIcon name="check" :size="11" /></span>
            <span class="tp-text">
              {{ item.title }}
              <span v-if="item.inToday" class="tp-dup">今日已有</span>
            </span>
          </button>
        </template>
        <p v-else-if="append" class="tp-empty">这个模板还没有条目。</p>
        <p v-else class="tp-empty">还没有模板，去设置里的「今日任务模板」先新增一个。</p>
      </div>
    </div>
    <div class="dlg-foot">
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="close">取消</button>
      <button
        type="button"
        class="btn btn-primary"
        data-act="tpl-append-ok"
        id="tpl-append-ok"
        :disabled="!(append?.canAppend ?? false)"
        @click="applyAppend"
      >
        追加
      </button>
    </div>
  </dialog>
</template>
