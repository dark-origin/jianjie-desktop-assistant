<script setup lang="ts">
/**
 * 数据页签：内容文件夹、配置导出/导入/重置。
 *
 * 导出弹窗是纯界面状态，内容由 `cfg-export` 命令生成的 `exportText` 提供；
 * 导入与重置先走应用级确认框，确认后再把决定交给命令。
 */
import { computed, ref, watch } from 'vue';

import { useConfirm } from '../../composables/useConfirm';
import { useSettingsStore } from '../../stores/useSettingsStore';

const settings = useSettingsStore();
const { confirm } = useConfirm();

/** 导出弹窗的原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 导出弹窗是否打开。 */
const exportOpen = ref(false);

/** 当前设置视图；未加载时为 `null`。 */
const view = computed(() => settings.state);
/** 导出文本，来自最近一次 `cfg-export`。 */
const exportText = computed(() => view.value?.exportText ?? '');

watch(exportOpen, (open) => {
  const dialog = dialogRef.value;
  if (!dialog) return;
  if (open && !dialog.open) dialog.showModal();
  if (!open && dialog.open) dialog.close();
});

/** 生成配置文本并打开导出弹窗。 */
async function openExport(): Promise<void> {
  await settings.dispatch('cfg-export');
  exportOpen.value = true;
}

/** 导入示例配置：确认后逐项覆盖草稿。 */
async function importConfig(): Promise<void> {
  const ok = await confirm({
    title: '导入配置',
    body: '将用示例配置覆盖当前设置（原型内演示）。',
    okLabel: '导入',
  });
  if (ok) await settings.dispatch('cfg-import');
}

/** 重置全部配置：确认后恢复默认并保留看板、今日与内容库标题。 */
async function resetConfig(): Promise<void> {
  const ok = await confirm({
    title: '重置全部配置',
    body: '恢复出厂默认，内容文件不会被删除。看板、今日清单与内容库标题会保留。',
    okLabel: '重置',
    danger: true,
  });
  if (ok) await settings.dispatch('cfg-reset');
}

/** 把导出文本写进剪贴板。 */
function copyExport(): void {
  void settings.dispatch('export-copy', { text: exportText.value });
}
</script>

<template>
  <div v-if="view">
    <section class="panel">
      <h2 class="panel-title">内容存放位置</h2>
      <div class="set-row">
        <div class="set-label"><span>内容文件夹</span><p>{{ view.libraryDir }}</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="lib-path" @click="settings.dispatch('lib-path')">更换目录</button>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">配置</h2>
      <div class="set-row">
        <div class="set-label"><span>导出配置</span><p>包含提醒、热键、外观与内容绑定</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="cfg-export" @click="openExport">导出</button>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>导入配置</span><p>导入后覆盖当前所有设置</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="cfg-import" @click="importConfig">导入</button>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>重置全部配置</span><p>恢复出厂默认，内容文件不会被删除</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-danger" data-act="cfg-reset" @click="resetConfig">重置</button>
        </div>
      </div>
    </section>

    <dialog ref="dialogRef" class="dialog" id="dlg-export" aria-labelledby="dlg-export-title" @cancel.prevent="exportOpen = false">
      <div class="dlg-head">
        <h2 id="dlg-export-title">导出配置</h2>
        <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="exportOpen = false">
          <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>
      <div class="dlg-body">
        <textarea class="code-area" id="export-text" aria-label="配置内容" readonly :value="exportText" />
      </div>
      <div class="dlg-foot">
        <div class="grow" />
        <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="exportOpen = false">关闭</button>
        <button type="button" class="btn btn-primary" data-act="export-copy" @click="copyExport">复制</button>
      </div>
    </dialog>
  </div>
</template>
