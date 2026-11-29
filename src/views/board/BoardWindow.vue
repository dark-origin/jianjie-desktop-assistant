<script setup lang="ts">
/**
 * 计划任务看板窗口：工具栏、分组网格与四个弹窗。
 *
 * 分组固定单行排列，宽度、分组名与任务树的规则都在后端。
 * 本组件只保存纯界面状态：哪个弹窗开着、编辑中的任务标题、导入方式与拖动中的分组。
 * DOM 结构与原型一致：`#lanes`、`article.lane[data-lane]`、`[data-act="board-add-lane"]` 等
 * 钩子供截图回归与界面用例使用。
 */
import { computed, onBeforeUnmount, ref } from 'vue';

import { MAX_TASK_DEPTH, TASK_DRAG_TYPE } from '../../api/contract';
import type { TaskLevel } from '../../api/types';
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

const board = useBoardStore();

/** 看板视图；`null` 表示尚未加载。 */
const view = computed<BoardLaneState | null>(() => board.state as BoardLaneState | null);
/** 分组列表。 */
const lanes = computed<LaneState[]>(() => view.value?.lanes ?? []);
/** 每个分组所在列的序号（从 1 开始），等于它在 `lanes` 里的下标 + 1。 */
const columns = computed<Map<string, number>>(() => {
  const result = new Map<string, number>();
  lanes.value.forEach((lane, index) => result.set(lane.id, index + 1));
  return result;
});
/** 网格列数：分组固定单行，列数即分组数。 */
const columnCount = computed(() => Math.max(1, lanes.value.length));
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
 * `index` 是「去掉被拖分组之后」的插入下标，`laneId` 负责高亮插入位置，
 * `side` 为竖线贴在目标分组的哪一侧，`tail` 表示落在最右侧空白区。
 */
interface DropHint {
  /** 目标位置去掉自身后的插入下标。 */
  index: number;
  /** 高亮哪个分组；行尾落点取最后一个分组。 */
  laneId: string;
  /** 竖线贴在该分组的左侧还是右侧。 */
  side: 'before' | 'after';
  /** 是否为行尾空白区域的落点。 */
  tail: boolean;
}

const dropHint = ref<DropHint | null>(null);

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

/** 目标分组列表里去掉被拖分组后的序列；插入下标以它为准，与 Rust 移除后再插入的语义对齐。 */
function lanePeers(): LaneState[] {
  return lanes.value.filter((lane) => lane.id !== dragging.value);
}

/** 指针落在某个分组的左/右半区：插到它之前/之后。 */
function hoverLane(payload: { id: string; side: 'before' | 'after' }): void {
  if (!dragging.value) return;
  if (payload.id === dragging.value) {
    // 停在被拖分组自己身上时不提示落点，避免误以为自己能插到自己旁边。
    dropHint.value = null;
    return;
  }
  const peers = lanePeers();
  const base = peers.findIndex((lane) => lane.id === payload.id);
  if (base < 0) return;
  dropHint.value = {
    index: payload.side === 'before' ? base : base + 1,
    laneId: payload.id,
    side: payload.side,
    tail: payload.side === 'after' && base === peers.length - 1,
  };
}

/** 指针在分组网格空白处：落到最近分组的左/右半区；落在自己身上时按末尾追加。 */
function hoverBlank(clientX: number): void {
  if (!dragging.value) return;
  const nodes = Array.from(document.querySelectorAll<HTMLElement>('#lanes .lane'));
  let bestId = '';
  let best = Number.POSITIVE_INFINITY;
  let bestSide: 'before' | 'after' = 'before';
  for (const node of nodes) {
    const id = node.dataset.lane ?? '';
    const rect = node.getBoundingClientRect();
    const center = rect.left + rect.width / 2;
    const distance = Math.abs(clientX - center);
    if (distance < best) {
      best = distance;
      bestId = id;
      bestSide = clientX < center ? 'before' : 'after';
    }
  }
  const peers = lanePeers();
  if (!bestId || bestId === dragging.value) {
    // 落点只碰到自己：按末尾处理，避免提示停在自己身上。
    const last = peers[peers.length - 1];
    if (!last) return;
    dropHint.value = { index: peers.length, laneId: last.id, side: 'after', tail: true };
    return;
  }
  const base = peers.findIndex((lane) => lane.id === bestId);
  if (base < 0) return;
  dropHint.value = {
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
  hoverBlank(event.clientX);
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
  hoverBlank(event.clientX);
  void commitDrop();
}

/** 提交一次移动：落在原位时直接跳过，其余交给 `lane-move`。 */
async function commitDrop(): Promise<void> {
  const id = dragging.value;
  const hint = dropHint.value;
  cancelDrag();
  if (!id || !hint) return;
  const current = lanePeers().findIndex((item) => item.id === id);
  if (current === hint.index) return;
  await run('lane-move', { id, index: hint.index });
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

/** 正在拖动的任务；`null` 表示当前没有任务拖动。 */
const taskDrag = ref<{ id: string; laneId: string } | null>(null);

/**
 * 任务拖动落点。
 *
 * `mode: 'cross'` 是跨组移动（被拖任务成为目标组一级任务，`index` 是一级任务插入
 * 下标）；`mode: 'inlane'` 是组内重排（层级跟随锚点行，`level` 即落点层级）。
 * `child` 为真表示落在任务行的右侧区域，被拖任务成为该行的子任务（`level` 已加一）。
 * `anchorId` 是横线贴在哪一行：组内贴悬停行，跨组贴锚点树的根/最后一行，空白区为空串。
 */
interface TaskDropHint {
  /** 落点种类：组内重排或跨组移动。 */
  mode: 'inlane' | 'cross';
  /** 目标分组 id。 */
  laneId: string;
  /** 跨组时目标分组一级任务里的插入下标；组内为 -1。 */
  index: number;
  /** 横线贴在哪条任务上；空白区落点为空串。 */
  anchorId: string;
  /** 横线贴在目标任务的上沿还是下沿。 */
  side: 'before' | 'after';
  /** 组内落点的目标层级；跨组恒为 1。 */
  level: number;
  /** 是否落在「成为该行子任务」的区域。 */
  child: boolean;
}

const taskHint = ref<TaskDropHint | null>(null);

/** 任务行右侧多大比例的区域算「成为该行的子任务」；其余区域按上/下半区成为同级。 */
const CHILD_ZONE_RATIO = 0.62;

/** 任务拖动中按 Esc 取消。 */
function onTaskDragKey(event: KeyboardEvent): void {
  if (event.key === 'Escape') cancelTaskDrag();
}

/** 清掉任务拖动与落点提示，并解绑取消拖动的键盘监听。 */
function cancelTaskDrag(): void {
  taskDrag.value = null;
  taskHint.value = null;
  window.removeEventListener('keydown', onTaskDragKey);
}

/**
 * 记录被拖动的任务及其所属分组。
 *
 * 分组拖动进行中时忽略任务拖动，避免两套拖拽状态同时生效。拖拽数据同时写入
 * 自定义类型，供分组列在 `dragover` 里同步判断这是任务拖动还是分组拖动。
 */
function startTaskDrag(laneId: string, taskId: string, event: DragEvent): void {
  if (dragging.value || !taskId) return;
  taskDrag.value = { id: taskId, laneId };
  taskHint.value = null;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData(TASK_DRAG_TYPE, taskId);
    event.dataTransfer.setData('text/plain', taskId);
  }
  window.addEventListener('keydown', onTaskDragKey);
}

/**
 * 找目标分组里某个任务所属一级任务的位置、根任务 id 与整棵树最后一行的 id。
 *
 * 扁平任务列表按显示顺序排列，从该任务向上扫到第一个一级任务就是它的根；
 * `ordinal` 是该根在一级任务里的序号，用于插入下标；`lastId` 是这棵树最后一个
 * 后代行，`after` 落点的横线要贴在它下面，否则横线会画到树内部。
 */
function rootOfTask(
  lane: LaneState,
  taskId: string,
): { ordinal: number; rootId: string; lastId: string } | null {
  const at = lane.tasks.findIndex((task) => task.id === taskId);
  if (at < 0) return null;
  for (let index = at; index >= 0; index -= 1) {
    if (lane.tasks[index].level === 1) {
      const ordinal = lane.tasks.slice(0, index).filter((task) => task.level === 1).length;
      let end = index;
      while (end + 1 < lane.tasks.length && lane.tasks[end + 1].level > 1) end += 1;
      return { ordinal, rootId: lane.tasks[index].id, lastId: lane.tasks[end].id };
    }
  }
  return null;
}

/** 任务能否投进这个分组：分组存在且为卡片视图（同组与跨组都允许）。 */
function canDropTaskIn(laneId: string): boolean {
  const drag = taskDrag.value;
  if (!drag) return false;
  const lane = lanes.value.find((item) => item.id === laneId);
  return Boolean(lane) && lane?.mode === 'card';
}

/** 写入落点；与当前落点完全相同时直接跳过，避免每次 dragover 都重渲染整个看板。 */
function setTaskHint(next: TaskDropHint): void {
  const current = taskHint.value;
  if (
    current &&
    current.mode === next.mode &&
    current.laneId === next.laneId &&
    current.index === next.index &&
    current.anchorId === next.anchorId &&
    current.side === next.side &&
    current.level === next.level &&
    current.child === next.child
  ) {
    return;
  }
  taskHint.value = next;
}

/** 拒绝投放：清掉落点并把光标改成「不可放置」，避免用户以为已经放下。 */
function rejectTaskDrop(event: DragEvent): void {
  taskHint.value = null;
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
}

/**
 * 被拖任务在扁平列表里的行范围与子树深度。
 *
 * 从该行向后连续取比它层级深的行就是整棵子树；`depth` 是子树的层数，
 * 用于判断落到某个层级会不会突破三级上限。
 */
function subtreeRange(
  lane: LaneState,
  taskId: string,
): { start: number; end: number; depth: TaskLevel } | null {
  const start = lane.tasks.findIndex((task) => task.id === taskId);
  if (start < 0) return null;
  const base = lane.tasks[start].level;
  let end = start;
  let deepest: TaskLevel = base;
  while (end + 1 < lane.tasks.length && lane.tasks[end + 1].level > base) {
    end += 1;
    deepest = Math.max(deepest, lane.tasks[end].level) as TaskLevel;
  }
  return { start, end, depth: (deepest - base + 1) as TaskLevel };
}

/** 指针落在分组某条任务行上：按该行上/下半区决定插到它前/后，层级跟随该行。 */
function hoverTaskRow(laneId: string, taskId: string, event: DragEvent): void {
  if (!canDropTaskIn(laneId)) {
    rejectTaskDrop(event);
    return;
  }
  const lane = lanes.value.find((item) => item.id === laneId);
  if (!lane) return;
  const drag = taskDrag.value;
  if (!drag) return;

  const row = (event.target as HTMLElement | null)?.closest<HTMLElement>('.task');
  const rect = row?.getBoundingClientRect();
  const side: 'before' | 'after' = rect && event.clientY >= rect.top + rect.height / 2 ? 'after' : 'before';
  const hovered = lane.tasks.findIndex((task) => task.id === taskId);
  const rowTask = lane.tasks[hovered];
  if (!rect || !rowTask) return;

  if (laneId === drag.laneId) {
    // 组内：左侧区域按上/下半区成为同级，右侧区域成为悬停行的子任务。
    const range = subtreeRange(lane, drag.id);
    if (!range || (hovered >= range.start && hovered <= range.end)) {
      rejectTaskDrop(event);
      return;
    }
    const child = event.clientX > rect.left + rect.width * CHILD_ZONE_RATIO && rowTask.level < MAX_TASK_DEPTH;
    const level = child ? rowTask.level + 1 : rowTask.level;
    if (level + range.depth - 1 <= MAX_TASK_DEPTH) {
      event.preventDefault();
      if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
      setTaskHint({ mode: 'inlane', laneId, index: -1, anchorId: taskId, side, level, child });
      return;
    }
    rejectTaskDrop(event);
    return;
  }

  // 跨组：被拖任务成为目标组一级任务，插在悬停行所属一级任务树之前/之后。
  const root = rootOfTask(lane, taskId);
  if (!root) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
  setTaskHint({
    mode: 'cross',
    laneId,
    index: root.ordinal + (side === 'after' ? 1 : 0),
    anchorId: side === 'after' ? root.lastId : root.rootId,
    side,
    level: 1,
    child: false,
  });
}

/** 指针落在分组空白区：成为一级任务追加到该分组末尾。 */
function hoverTaskBlank(laneId: string, event: DragEvent): void {
  if (!canDropTaskIn(laneId)) {
    rejectTaskDrop(event);
    return;
  }
  const lane = lanes.value.find((item) => item.id === laneId);
  if (!lane) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
  const drag = taskDrag.value;
  const sameLane = drag !== null && drag.laneId === laneId;
  const roots = lane.tasks.filter((task) => task.level === 1);
  // 尾部落点横线贴在最后一个一级任务上；隐藏已完成时贴在最后一个可见根，
  // 否则锚点是被隐藏的已完成行，用户看不到落点提示。
  const visibleRoots = view.value?.hideDone ? roots.filter((task) => !task.done) : roots;
  const anchorId = sameLane ? (visibleRoots[visibleRoots.length - 1] ?? roots[roots.length - 1])?.id ?? '' : '';
  setTaskHint({
    mode: sameLane ? 'inlane' : 'cross',
    laneId,
    index: roots.length,
    anchorId,
    side: 'after',
    level: 1,
    child: false,
  });
}

/** 在分组上释放任务：组内走重排命令，跨组走移动命令。 */
async function commitTaskDrop(laneId: string): Promise<void> {
  const drag = taskDrag.value;
  const hint = taskHint.value;
  cancelTaskDrag();
  if (!drag || !hint || hint.laneId !== laneId) return;
  if (hint.mode === 'inlane') {
    if (drag.laneId !== hint.laneId || !hint.anchorId) return;
    await run('todo-reorder', {
      laneId: drag.laneId,
      taskId: drag.id,
      anchorId: hint.anchorId,
      before: hint.side === 'before',
      level: hint.level,
    });
    return;
  }
  if (drag.laneId === hint.laneId) return;
  await run('todo-move', {
    fromLane: drag.laneId,
    taskId: drag.id,
    toLane: hint.laneId,
    index: hint.index,
  });
}

onBeforeUnmount(cancelDrag);
onBeforeUnmount(cancelTaskDrag);

/** 分组在网格里的位置与主题色。 */
function laneStyle(lane: LaneState): Record<string, string> {
  return {
    '--lane-color': lane.color,
    gridColumn: String(columns.value.get(lane.id) ?? 1),
  };
}

/** 切换最大化：原生命令直接改当前窗口，状态由 `window://maximized` 事件回填。 */
function toggleMax(): void {
  void board.dispatch('window_toggle_maximize');
}

/** 切换「隐藏已完成」：开关状态由看板视图持有。 */
function toggleHideDone(): void {
  void run('board-hide-done');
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
        <button
          type="button"
          class="btn btn-ghost btn-sm"
          data-act="board-hide-done"
          :aria-pressed="view?.hideDone ? 'true' : 'false'"
          :title="view?.hideDone ? '显示已完成的卡片' : '隐藏已完成的卡片'"
          @click="toggleHideDone"
        >
          {{ view?.hideDone ? '显示已完成' : '隐藏已完成' }}
        </button>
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
        :data-hide-done="view?.hideDone ? 'true' : 'false'"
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
          :task-dragging-id="taskDrag?.id ?? ''"
          :task-hint="taskHint"
          @edit="openTaskEditor"
          @dragstart="startDrag"
          @dragover="hoverLane"
          @drop="commitDrop"
          @dragend="cancelDrag"
          @task-dragstart="startTaskDrag"
          @task-dragend="cancelTaskDrag"
          @task-dragover="hoverTaskRow"
          @task-blank-over="hoverTaskBlank"
          @task-drop="commitTaskDrop"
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
