<script setup lang="ts">
/**
 * 计划任务看板窗口：工具栏、分组网格与四个弹窗。
 *
 * 视图与完成数全部来自 `useBoardStore`；行数、宽度、分组名与任务树的规则都在 Mock。
 * 本组件只保存纯界面状态：哪个弹窗开着、编辑中的任务标题、导入方式与拖动中的分组。
 * DOM 结构与原型一致：`#lanes`、`article.lane[data-lane]`、`[data-act="board-lines"]` 等
 * 钩子供截图回归与界面用例使用。
 */
import { computed, onBeforeUnmount, ref } from 'vue';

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
 * 当前落点提示。
 *
 * `row` 是目标行号，`index` 是该行「去掉被拖分组之后」的插入下标，
 * `laneId` 负责高亮插入位置，`side` 为竖线贴在目标分组的哪一侧。
 */
interface DropHint {
  /** 目标行号，0 到 `lines - 1`。 */
  row: number;
  /** 目标行去掉自身后的插入下标。 */
  index: number;
  /** 高亮哪个分组；行尾落点取该行最后一个分组。 */
  laneId: string;
  /** 竖线贴在该分组的左侧还是右侧。 */
  side: 'before' | 'after';
  /** 是否为行尾空白区域的落点。 */
  tail: boolean;
}

const dropHint = ref<DropHint | null>(null);

/** 目标行里除被拖分组以外的分组，顺序即行内顺序。 */
function rowPeers(row: number): LaneState[] {
  return lanes.value.filter((lane) => lane.row === row && lane.id !== dragging.value);
}

/** 清掉拖动与落点提示，并解绑取消拖动的键盘监听。 */
function cancelDrag(): void {
  dragging.value = '';
  dropHint.value = null;
  window.removeEventListener('keydown', onDragKey);
}

/** 拖动中按 Esc 取消：清状态并放弃本次移动。 */
function onDragKey(event: KeyboardEvent): void {
  if (event.key === 'Escape') cancelDrag();
}

/** 记录被拖动的分组。 */
function startDrag(id: string): void {
  dragging.value = id;
  dropHint.value = null;
  window.addEventListener('keydown', onDragKey);
}

/** 指针落在某个分组的左/右半区：插到它之前/之后。 */
function hoverLane(payload: { id: string; side: 'before' | 'after' }): void {
  if (!dragging.value) return;
  if (payload.id === dragging.value) {
    // 停在被拖分组自己身上时不提示落点，避免误以为自己能插到自己旁边。
    dropHint.value = null;
    return;
  }
  const target = lanes.value.find((lane) => lane.id === payload.id);
  if (!target) return;
  const peers = rowPeers(target.row);
  const base = peers.findIndex((lane) => lane.id === target.id);
  if (base < 0) return;
  dropHint.value = {
    row: target.row,
    index: payload.side === 'before' ? base : base + 1,
    laneId: target.id,
    side: payload.side,
    tail: false,
  };
}

/** 按落点纵坐标找最近的已存在分组行；没有分组时返回 `null`。 */
function nearestRow(clientY: number): number | null {
  const nodes = Array.from(document.querySelectorAll<HTMLElement>('#lanes .lane'));
  let row: number | null = null;
  let best = Number.POSITIVE_INFINITY;
  for (const node of nodes) {
    const lane = lanes.value.find((item) => item.id === node.dataset.lane);
    if (!lane) continue;
    const rect = node.getBoundingClientRect();
    const distance = Math.abs(clientY - (rect.top + rect.height / 2));
    if (distance < best) {
      best = distance;
      row = lane.row;
    }
  }
  return row;
}

/** 指针在分组网格空白处：落到最近分组的左/右半区；超出最右分组时即行尾追加。 */
function hoverBlank(clientX: number, clientY: number): void {
  if (!dragging.value) return;
  const row = nearestRow(clientY);
  if (row === null) return;
  const ids = new Set(lanes.value.filter((lane) => lane.row === row).map((lane) => lane.id));
  const nodes = Array.from(document.querySelectorAll<HTMLElement>('#lanes .lane'));
  let bestId = '';
  let best = Number.POSITIVE_INFINITY;
  let bestSide: 'before' | 'after' = 'before';
  for (const node of nodes) {
    const id = node.dataset.lane ?? '';
    if (!ids.has(id)) continue;
    const rect = node.getBoundingClientRect();
    const center = rect.left + rect.width / 2;
    const distance = Math.abs(clientX - center);
    if (distance < best) {
      best = distance;
      bestId = id;
      bestSide = clientX < center ? 'before' : 'after';
    }
  }
  if (!bestId || bestId === dragging.value) {
    // 落点只碰到自己：按行尾处理，避免提示停在自己身上。
    const peers = rowPeers(row);
    const last = peers[peers.length - 1];
    if (!last) return;
    dropHint.value = { row, index: peers.length, laneId: last.id, side: 'after', tail: true };
    return;
  }
  const peers = rowPeers(row);
  const base = peers.findIndex((lane) => lane.id === bestId);
  if (base < 0) return;
  dropHint.value = {
    row,
    index: bestSide === 'before' ? base : base + 1,
    laneId: bestId,
    side: bestSide,
    tail: bestSide === 'after' && base === peers.length - 1,
  };
}

/** 指针在分组网格空白处移动：更新插入落点。 */
function onLanesDragOver(event: DragEvent): void {
  if ((event.target as HTMLElement | null)?.closest('.lane')) return;
  event.preventDefault();
  hoverBlank(event.clientX, event.clientY);
}

/** 指针离开分组网格：清掉落点提示，拖动本身继续。 */
function onLanesDragLeave(event: DragEvent): void {
  const next = event.relatedTarget as Node | null;
  if (next && (event.currentTarget as HTMLElement).contains(next)) return;
  dropHint.value = null;
}

/** 在分组网格空白处释放：按当前落点提交。 */
function onLanesDrop(event: DragEvent): void {
  if ((event.target as HTMLElement | null)?.closest('.lane')) return;
  event.preventDefault();
  hoverBlank(event.clientX, event.clientY);
  void commitDrop();
}

/** 提交一次移动：同位置落点直接跳过，其余交给 `lane-move`。 */
async function commitDrop(): Promise<void> {
  const id = dragging.value;
  const hint = dropHint.value;
  cancelDrag();
  if (!id || !hint) return;
  const lane = lanes.value.find((item) => item.id === id);
  if (!lane) return;
  if (lane.row === hint.row) {
    const current = lanes.value.filter((item) => item.row === hint.row).findIndex((item) => item.id === id);
    if (current === hint.index) return;
  }
  await run('lane-move', { id, row: hint.row, index: hint.index });
}

/** 某分组当前的插入指示方向；没有提示时为空字符串。 */
function dropSideOf(laneId: string): 'before' | 'after' | '' {
  const hint = dropHint.value;
  if (!hint || hint.laneId !== laneId) return '';
  return hint.side;
}

/** 插入竖线是否落在该分组的行尾空白处。 */
function isDropTail(laneId: string): boolean {
  return dropHint.value?.laneId === laneId && dropHint.value.tail;
}

/** 发命令并取回带附加字段的视图。 */
async function run<T = BoardState>(name: string, args?: Record<string, unknown>): Promise<T> {
  return board.dispatch<T>(name, args);
}

onBeforeUnmount(cancelDrag);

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
        :data-drop-row="dropHint ? String(dropHint.row) : undefined"
        :data-drop-index="dropHint ? String(dropHint.index) : undefined"
        :style="{ '--lane-cols': String(columnCount), '--lane-w': `${view?.laneWidth ?? 360}px` }"
        @dragover="onLanesDragOver"
        @dragleave="onLanesDragLeave"
        @drop="onLanesDrop"
      >
        <LaneColumn
          v-for="lane in lanes"
          :key="lane.id"
          :lane="lane"
          :style="laneStyle(lane)"
          :dragging="dragging === lane.id"
          :drop-side="dropSideOf(lane.id)"
          :drop-tail="isDropTail(lane.id)"
          @edit="openTaskEditor"
          @dragstart="startDrag"
          @dragover="hoverLane"
          @drop="commitDrop"
          @dragend="cancelDrag"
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
