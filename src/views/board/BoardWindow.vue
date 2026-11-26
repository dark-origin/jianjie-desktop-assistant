<script setup lang="ts">
/**
 * 计划任务看板窗口：工具栏、分组网格与四个弹窗。
 *
 * 视图与完成数全部来自 `useBoardStore`；行数、宽度、分组名与任务树的规则都在 Mock。
 * 本组件只保存纯界面状态：哪个弹窗开着、编辑中的任务标题、导入方式与拖动中的分组。
 * DOM 结构与原型一致：`#lanes`、`article.lane[data-lane]`、`[data-act="board-lines"]` 等
 * 钩子供截图回归与界面用例使用。
 */
import { computed, ref } from 'vue';

import AppIcon from '../../components/AppIcon.vue';
import WinFrame from '../../components/WinFrame.vue';
import { confirm } from '../../composables/useConfirm';
import { useBoardStore } from '../../stores/useBoardStore';
import type { BoardLaneState, BoardState, GroupRow, LaneState } from './dialogTypes';
import GroupDialog from './GroupDialog.vue';
import LaneColumn from './LaneColumn.vue';
import LaneDialog from './LaneDialog.vue';
import MdExportDialog from './MdExportDialog.vue';
import MdImportDialog from './MdImportDialog.vue';
import TaskEditDialog from './TaskEditDialog.vue';

/** 分组行数的三个可选值。 */
const LINE_OPTIONS = [1, 2, 3] as const;

const board = useBoardStore();

/** 看板视图；`null` 表示尚未加载。 */
const view = computed<BoardLaneState | null>(() => board.state as BoardLaneState | null);
/** 分组列表。 */
const lanes = computed<LaneState[]>(() => view.value?.lanes ?? []);
/** 每个分组所在列的序号（从 1 开始），用于网格定位。 */
const columns = computed<Map<string, number>>(() => {
  const counters = new Map<number, number>();
  const result = new Map<string, number>();
  for (const lane of lanes.value) {
    const next = (counters.get(lane.row) ?? 0) + 1;
    counters.set(lane.row, next);
    result.set(lane.id, next);
  }
  return result;
});
/** 最多一行的分组数，决定网格列数。 */
const columnCount = computed(() => Math.max(1, ...columns.value.values()));
/** 分组管理草稿。 */
const groupRows = computed<GroupRow[]>(() => view.value?.groupDraft ?? []);

const taskRef = ref<InstanceType<typeof TaskEditDialog> | null>(null);
const laneRef = ref<InstanceType<typeof LaneDialog> | null>(null);
const exportRef = ref<InstanceType<typeof MdExportDialog> | null>(null);

const taskOpen = ref(false);
const taskId = ref('');
const taskLaneId = ref('');
const taskTitle = ref('');
const laneOpen = ref(false);
const laneColor = ref('#07C160');
const groupOpen = ref(false);
const mdOpen = ref(false);
const mdMode = ref<'replace' | 'append'>('replace');
const exportOpen = ref(false);
const exportText = ref('');
/** 拖动中的分组 id。 */
const dragging = ref('');

/**
 * 发命令并取回带附加字段的视图。
 *
 * @param name 命令 id。
 * @param args 命令入参。
 * @returns 命令原始返回值。
 */
async function run<T = BoardState>(name: string, args?: Record<string, unknown>): Promise<T> {
  return board.dispatch<T>(name, args);
}

/** 分组在网格里的位置与主题色。 */
function laneStyle(lane: LaneState): Record<string, string> {
  return {
    '--lane-color': lane.color,
    gridRow: String(lane.row + 1),
    gridColumn: String(columns.value.get(lane.id) ?? 1),
  };
}

/** 切换最大化：原生命令直接改当前窗口，状态由 `window://maximized` 事件回填。 */
function toggleMax(): void {
  void board.dispatch('window_toggle_maximize');
}

/** 切换分组行数。 */
function setLines(n: number): void {
  void run('board-lines', { n });
}

/** 打开新增分组弹窗，配色由命令给出。 */
async function openLaneDialog(): Promise<void> {
  const result = await run<BoardState>('board-add-lane');
  laneColor.value = result.laneDraft?.color ?? '#07C160';
  laneOpen.value = true;
}

/** 创建分组：名称为空时保持弹窗并重新聚焦。 */
async function createLane(payload: { name: string; color: string }): Promise<void> {
  const result = await run<{ ok?: boolean }>('lane-create', payload);
  if (result.ok === false) {
    laneRef.value?.focusName();
    return;
  }
  laneOpen.value = false;
}

/** 打开任务编辑弹窗。 */
function openTaskEditor(id: string): void {
  const lane = lanes.value.find((item) => item.tasks.some((task) => task.id === id));
  const task = lane?.tasks.find((item) => item.id === id);
  if (!lane || !task) return;
  taskId.value = task.id;
  taskLaneId.value = lane.id;
  taskTitle.value = task.title;
  taskOpen.value = true;
}

/** 保存任务标题：为空时保持弹窗打开并聚焦。 */
async function saveTask(title: string): Promise<void> {
  const result = await run<{ ok?: boolean }>('task-save', {
    laneId: taskLaneId.value,
    taskId: taskId.value || undefined,
    title,
  });
  if (result.ok === false) {
    taskRef.value?.focusTitle();
    return;
  }
  taskOpen.value = false;
}

/** 删除当前编辑的任务。 */
async function deleteTask(): Promise<void> {
  const ok = await confirm({
    title: '删除任务',
    body: `「${taskTitle.value}」及其子任务会一起删除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (!ok) return;
  await run('task-delete', { laneId: taskLaneId.value, taskId: taskId.value });
  taskOpen.value = false;
}

/** 打开分组管理，草稿从命令取。 */
async function openGroupDialog(): Promise<void> {
  await run('group-open');
  groupOpen.value = true;
}

/** 删除分组管理里的一行：先确认再让命令立即删除。 */
async function removeGroupRow(index: number): Promise<void> {
  const row = groupRows.value[index];
  if (!row) return;
  const count = lanes.value.find((lane) => lane.id === row.id)?.total ?? 0;
  const ok = await confirm({
    title: '删除分组',
    body: `「${row.name}」${count ? `及其 ${count} 个任务` : ''}会一起移除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) await run('group-del', { index });
}

/** 保存分组管理。 */
async function saveGroups(): Promise<void> {
  await run('group-save');
  groupOpen.value = false;
}

/** 打开导入弹窗，方式由命令给出。 */
async function openImport(): Promise<void> {
  const result = await run<BoardState>('board-import');
  mdMode.value = result.mdImport?.mode ?? 'replace';
  mdOpen.value = true;
}

/** 切换导入方式。 */
async function changeImportMode(mode: 'replace' | 'append'): Promise<void> {
  const result = await run<BoardState>('md-mode', { mode });
  mdMode.value = result.mdMode ?? mode;
}

/** 执行导入；没有可导入内容时保持弹窗打开。 */
async function submitImport(payload: { text: string; mode: 'replace' | 'append' }): Promise<void> {
  const result = await run<{ ok?: boolean }>('md-import-run', payload);
  if (result.ok === false) return;
  mdOpen.value = false;
}

/** 打开导出弹窗并取回文本。 */
async function openExport(): Promise<void> {
  const result = await run<BoardState>('board-export');
  exportText.value = result.exportText ?? '';
  exportOpen.value = true;
}

/** 复制导出文本：先写剪贴板，再让命令给提示条。 */
async function copyExport(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    await run('board-export', { copy: true });
  } catch {
    // 剪贴板不可用时退回全选，用户按 Ctrl+C 即可复制。
    exportRef.value?.selectAll();
  }
}

/** 记录被拖动的分组。 */
function startDrag(id: string): void {
  dragging.value = id;
}

/** 拖到目标分组上：按目标行与列插入。 */
async function dropOnLane(targetId: string): Promise<void> {
  const id = dragging.value;
  dragging.value = '';
  if (!id || id === targetId) return;
  const target = lanes.value.find((lane) => lane.id === targetId);
  if (!target) return;
  const index = lanes.value.filter((lane) => lane.row === target.row).findIndex((lane) => lane.id === targetId);
  await run('lane-move', { id, row: target.row, index });
}
</script>

<template>
  <WinFrame label="计划任务看板" title="计划任务看板" sub="泳道 · 多级任务 · 双视图同步" window-name="board">
    <template #ctrls>
      <button
        type="button"
        class="wc"
        data-act="window-toggle-maximize"
        :data-max="board.maximized ? 'true' : 'false'"
        :aria-pressed="board.maximized ? 'true' : 'false'"
        :aria-label="board.maximized ? '还原窗口' : '最大化窗口'"
        :title="board.maximized ? '还原窗口' : '最大化窗口'"
        @click="toggleMax"
      >
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M8 4H4v4M20 16v4h-4M4 16v4h4M16 4h4v4" />
        </svg>
      </button>
    </template>

    <div class="board">
      <div class="board-toolbar">
        <h2 class="board-title">计划任务</h2>
        <span class="progress-badge" id="board-progress"><i />完成 {{ view?.done ?? 0 }} / {{ view?.total ?? 0 }}</span>
        <div class="grow" />
        <span class="hint">看板宽度 <b id="lane-w-label">{{ view?.laneWidth ?? 360 }}</b> px · 拖动分组右边缘调整</span>
        <span class="hint">分组行数</span>
        <div class="seg" role="group" aria-label="分组排列行数">
          <button
            v-for="n in LINE_OPTIONS"
            :key="n"
            type="button"
            data-act="board-lines"
            :data-n="n"
            :aria-pressed="(view?.lines ?? 2) === n ? 'true' : 'false'"
            @click="setLines(n)"
          >
            {{ n }} 行
          </button>
        </div>
        <button type="button" class="icon-btn" data-act="group-open" aria-label="分组管理" title="分组管理" @click="openGroupDialog">
          <AppIcon name="sliders" :size="15" />
        </button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="board-add-lane" @click="openLaneDialog">＋ 新增分组</button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="board-import" @click="openImport">导入 Markdown</button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="board-export" @click="openExport">导出 Markdown</button>
      </div>
      <div
        class="lanes"
        id="lanes"
        aria-label="任务分组泳道"
        :data-lines="view?.lines ?? 2"
        :style="{ '--lane-cols': String(columnCount), '--lane-w': `${view?.laneWidth ?? 360}px` }"
      >
        <LaneColumn
          v-for="lane in lanes"
          :key="lane.id"
          :lane="lane"
          :style="laneStyle(lane)"
          @edit="openTaskEditor"
          @dragstart="startDrag"
          @drop="dropOnLane"
        />
      </div>
    </div>

    <TaskEditDialog
      ref="taskRef"
      :open="taskOpen"
      :title="taskTitle"
      :can-delete="Boolean(taskId)"
      @close="taskOpen = false"
      @save="saveTask"
      @delete="deleteTask"
    />
    <LaneDialog ref="laneRef" :open="laneOpen" :default-color="laneColor" @close="laneOpen = false" @create="createLane" />
    <GroupDialog
      :open="groupOpen"
      :rows="groupRows"
      @close="groupOpen = false"
      @add="run('group-add')"
      @up="run('group-up', { index: $event })"
      @down="run('group-down', { index: $event })"
      @color="(index, color) => run('group-color', { index, color })"
      @rename="(index, name) => run('group-name', { index, name })"
      @remove="removeGroupRow"
      @save="saveGroups"
    />
    <MdImportDialog
      :open="mdOpen"
      :mode="mdMode"
      @close="mdOpen = false"
      @mode-change="changeImportMode"
      @submit="submitImport"
    />
    <MdExportDialog ref="exportRef" :open="exportOpen" :text="exportText" @close="exportOpen = false" @copy="copyExport" />
  </WinFrame>
</template>

<style src="../../styles/modules/09-board.css"></style>
