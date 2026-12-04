<script setup lang="ts">
/**
 * 任务看板窗口：工具栏、分组网格与四个弹窗。
 *
 * 分组固定单行排列，宽度、分组名与任务树的规则都在后端。
 * 本组件只保存纯界面状态：哪个弹窗开着、编辑中的任务标题、导入方式与拖动中的分组。
 * DOM 结构与原型一致：`#lanes`、`article.lane[data-lane]` 等钩子供截图回归与界面用例使用。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

import { LANE_COLORS } from '../../api/contract';
import AppIcon from '../../components/AppIcon.vue';
import WinFrame from '../../components/WinFrame.vue';
import { confirm } from '../../composables/useConfirm';
import { useBoardStore } from '../../stores/useBoardStore';
import type { BoardLaneState, BoardState, CategoryRow, GroupRow, LaneState } from './dialogTypes';
import CategoryDialog from './CategoryDialog.vue';
import GroupDialog from './GroupDialog.vue';
import LaneColumn from './LaneColumn.vue';
import MdExportDialog from './MdExportDialog.vue';
import MdImportDialog from './MdImportDialog.vue';
import TaskEditDialog from './TaskEditDialog.vue';

const board = useBoardStore();

/** 看板视图；`null` 表示尚未加载。 */
const view = computed<BoardLaneState | null>(() => board.state as BoardLaneState | null);
/** 分组列表（全部）。 */
const lanes = computed<LaneState[]>(() => view.value?.lanes ?? []);
/** 分组管理草稿。 */
const groupRows = computed<GroupRow[]>(() => view.value?.groupDraft ?? []);
/** 类别管理草稿。 */
const categoryRows = computed<CategoryRow[]>(() => view.value?.categoryDraft ?? []);
/** 类别视图：导航栏数据，来自后端投影。 */
const categories = computed(() => view.value?.categories ?? []);
/** 是否需要渲染导航栏：只有存在类别视图时才出现。 */
const hasCategories = computed(() => categories.value.length > 0);
/** 当前选中的类别 id；`all` 表示全部。纯界面状态，不落盘。 */
const activeCategory = ref<string>('all');

/** 类别侧栏是否展开；折叠后只留一个展开按钮。纯界面状态。 */
const navOpen = ref(true);

/** 类别侧栏宽度（像素）；纯界面状态，拖动右缘把手调整。 */
const navWidth = ref(168);

/** 类别侧栏宽度的可调范围。 */
const NAV_MIN_W = 120;
const NAV_MAX_W = 360;

/** 拖拽调宽中。 */
let resizingNav = false;

/** 开始拖拽侧栏右缘。 */
function startNavResize(event: MouseEvent): void {
  event.preventDefault();
  resizingNav = true;
  window.addEventListener('mousemove', onNavResize);
  window.addEventListener('mouseup', endNavResize);
}

/** 拖拽中按指针横坐标更新宽度。 */
function onNavResize(event: MouseEvent): void {
  if (!resizingNav) return;
  const nav = document.getElementById('category-nav');
  if (!nav) return;
  const rect = nav.getBoundingClientRect();
  navWidth.value = Math.min(NAV_MAX_W, Math.max(NAV_MIN_W, event.clientX - rect.left));
}

/** 结束拖拽并解绑监听。 */
function endNavResize(): void {
  resizingNav = false;
  window.removeEventListener('mousemove', onNavResize);
  window.removeEventListener('mouseup', endNavResize);
}

/** 分组右键菜单状态：目标分组、坐标与编辑草稿。 */
const laneMenu = ref<null | {
  x: number;
  y: number;
  lane: LaneState;
  name: string;
  color: string;
  categoryId: string;
}>(null);

/** 类别右键菜单状态：目标类别、坐标与草稿。 */
const categoryMenu = ref<null | { x: number; y: number; id: string; name: string; color: string }>(null);

/** 类别行拖动排序的插入提示：目标类别与相对方向。 */
const catDropHint = ref<null | { id: string; side: 'before' | 'after' }>(null);

/** 正在拖动排序的类别 id；空串表示未在拖动。 */
let draggingCategory = '';

/** 打开分组右键菜单。 */
function openLaneMenu(lane: LaneState, event: MouseEvent): void {
  event.preventDefault();
  categoryMenu.value = null;
  laneMenu.value = {
    x: event.clientX,
    y: event.clientY,
    lane,
    name: lane.name,
    color: lane.color,
    categoryId: lane.categoryId ?? '',
  };
}

/** 打开类别右键菜单。 */
function openCategoryMenu(category: { id: string; name: string; color: string }, event: MouseEvent): void {
  event.preventDefault();
  laneMenu.value = null;
  categoryMenu.value = { x: event.clientX, y: event.clientY, ...category };
}

/** 关闭两个右键菜单。 */
function closeMenus(): void {
  laneMenu.value = null;
  categoryMenu.value = null;
}

/** 右键菜单的防溢出定位样式。 */
function ctxStyle(x: number, y: number, w: number, h: number): Record<string, string> {
  return {
    left: `${Math.min(x, window.innerWidth - w)}px`,
    top: `${Math.min(y, window.innerHeight - h)}px`,
  };
}

/** 提交分组右键菜单的修改。 */
function applyLaneEdit(): void {
  const menu = laneMenu.value;
  if (!menu) return;
  const name = menu.name.trim();
  if (!name) return;
  void run('lane-edit', {
    id: menu.lane.id,
    name,
    color: menu.color,
    categoryId: menu.categoryId,
  });
  closeMenus();
}

/** 提交类别右键菜单的修改；空白处菜单走新建。 */
function applyCategoryEdit(): void {
  const menu = categoryMenu.value;
  if (!menu) return;
  const name = menu.name.trim();
  if (!name) return;
  const index = categories.value.findIndex((item) => item.id === menu.id);
  if (index >= 0) {
    void run('category-name', { index, name });
    void run('category-color', { index, color: menu.color });
    void run('category-save');
  }
  closeMenus();
}

/** 在导航栏空白处右键新建类别。 */
function createCategoryFromBlank(): void {
  closeMenus();
  void openCategoryDialog();
}

/** 开始拖动一个类别排序。 */
function startCategoryDrag(id: string): void {
  draggingCategory = id;
}

/** 拖动经过某个类别行：按指针在行的上/下半区提示插入位置。 */
function onCategoryRowDragOver(id: string, event: DragEvent): void {
  if (!draggingCategory || draggingCategory === id) return;
  event.preventDefault();
  const row = (event.currentTarget as HTMLElement).getBoundingClientRect();
  catDropHint.value = {
    id,
    side: event.clientY < row.top + row.height / 2 ? 'before' : 'after',
  };
}

/** 松手提交类别顺序；插入下标按移除自身后的序列计算。 */
function onCategoryRowDrop(_id: string, event: DragEvent): void {
  event.preventDefault();
  event.stopPropagation();
  const hint = catDropHint.value;
  catDropHint.value = null;
  const fromId = draggingCategory;
  draggingCategory = '';
  if (!fromId || !hint || fromId === hint.id) return;
  const others = categories.value.filter((item) => item.id !== fromId);
  const base = others.findIndex((item) => item.id === hint.id);
  if (base < 0) return;
  const index = hint.side === 'before' ? base : base + 1;
  void run('category-move', { id: fromId, index });
}

/** 离开类别行时清掉插入提示。 */
function onCategoryRowDragLeave(): void {
  catDropHint.value = null;
}

/** 显示中的分组：按选中类别过滤，折叠类别下的分组整列隐藏（需求 09 的 R09-25）。 */
const visibleLanes = computed<LaneState[]>(() => {
  const active = activeCategory.value;
  if (!hasCategories.value || active === 'all') {
    const foldedIds = new Set(
      categories.value.filter((item) => item.folded).flatMap((item) => item.laneIds),
    );
    return lanes.value.filter((lane) => !foldedIds.has(lane.id));
  }
  const category = categories.value.find((item) => item.id === active);
  if (!category) return lanes.value;
  const ids = new Set(category.laneIds);
  return lanes.value.filter((lane) => ids.has(lane.id));
});

/**
 * 每个可见分组所在列的序号（从 1 开始），按当前筛选结果重新连续编号。
 *
 * 必须基于 `visibleLanes` 而不是全部分组：跨分类拖动后，被筛掉的分组若仍占着
 * 原来的列号，剩下的分组就会从第 3、第 4 列开始显示，留下空位。
 */
const columns = computed<Map<string, number>>(() => {
  const result = new Map<string, number>();
  visibleLanes.value.forEach((lane, index) => result.set(lane.id, index + 1));
  return result;
});

/** 网格列数：分组固定单行，列数即显示中的分组数。 */
const columnCount = computed(() => Math.max(1, visibleLanes.value.length));

const taskRef = ref<InstanceType<typeof TaskEditDialog> | null>(null);
const exportRef = ref<InstanceType<typeof MdExportDialog> | null>(null);

const taskOpen = ref(false);
const taskId = ref('');
const taskLaneId = ref('');
const taskTitle = ref('');
/** 新建子任务时的父任务 id；空串表示编辑已有任务。 */
const parentTaskId = ref('');
const groupOpen = ref(false);
const categoryOpen = ref(false);
const mdOpen = ref(false);
const mdMode = ref<'replace' | 'append'>('replace');
const exportOpen = ref(false);
const exportText = ref('');
/** 拖动中的分组 id。 */
const dragging = ref('');
/** 看板内容缩放百分比，仅属于当前窗口的展示偏好。 */
const zoom = ref(100);
/** 看板窗口是否已置顶。 */
const alwaysOnTop = ref(false);
const MIN_ZOOM = 75;
const MAX_ZOOM = 150;
const ZOOM_STEP = 10;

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

/** 调整看板展示比例，限制在便于阅读且不破坏布局的范围。 */
function changeZoom(delta: number): void {
  zoom.value = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom.value + delta));
}

/** Ctrl + 滚轮缩放本窗口的看板，阻止浏览器/WebView 默认页面缩放。 */
function onZoomWheel(event: WheelEvent): void {
  if (!event.ctrlKey) return;
  event.preventDefault();
  changeZoom(event.deltaY < 0 ? ZOOM_STEP : -ZOOM_STEP);
}

onMounted(() => {
  window.addEventListener('wheel', onZoomWheel, { passive: false });
  // 点菜单外任意位置收起看板右键菜单。
  document.addEventListener('click', closeMenus);
  void syncAlwaysOnTop();
});
onBeforeUnmount(() => {
  cancelDrag();
  window.removeEventListener('wheel', onZoomWheel);
  document.removeEventListener('click', closeMenus);
  endNavResize();
});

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

/** 读取置顶状态；传输失败时保留当前显示状态并记录上下文。 */
async function syncAlwaysOnTop(): Promise<void> {
  const result = await board.dispatch<unknown>('window-always-on-top');
  if (typeof result === 'boolean') {
    alwaysOnTop.value = result;
    return;
  }
  console.error('[board] 读取窗口置顶状态失败', { operation: 'window-always-on-top', result });
}

/** 切换看板窗口的系统全局置顶状态。 */
async function toggleAlwaysOnTop(): Promise<void> {
  const enabled = !alwaysOnTop.value;
  const result = await board.dispatch<unknown>('window-always-on-top', { enabled });
  if (typeof result === 'boolean') {
    alwaysOnTop.value = result;
    return;
  }
  console.error('[board] 切换窗口置顶状态失败', {
    operation: 'window-always-on-top',
    enabled,
    result,
  });
}

/** 切换「隐藏已完成」：开关状态由看板视图持有。 */
function toggleHideDone(): void {
  void run('board-hide-done');
}

/** 切换「标题只显示一行」：开关状态由看板视图持有。 */
function toggleFoldTitle(): void {
  void run('board-fold-title');
}

/** 打开任务编辑弹窗。 */
function openTaskEditor(id: string): void {
  const lane = lanes.value.find((item) => item.tasks.some((task) => task.id === id));
  const task = lane?.tasks.find((item) => item.id === id);
  if (!lane || !task) return;
  taskId.value = task.id;
  parentTaskId.value = '';
  taskLaneId.value = lane.id;
  taskTitle.value = task.title;
  taskOpen.value = true;
}

/** 在父任务下打开「新增任务」弹窗。 */
function openChildTaskEditor(parentId: string): void {
  const lane = lanes.value.find((item) => item.tasks.some((task) => task.id === parentId));
  if (!lane) return;
  taskId.value = '';
  parentTaskId.value = parentId;
  taskLaneId.value = lane.id;
  taskTitle.value = '';
  taskOpen.value = true;
}

/** 保存任务标题：为空时保持弹窗打开并聚焦；连续创建时清空标题等下一次输入。 */
async function saveTask(title: string, continuous: boolean): Promise<void> {
  const result = parentTaskId.value
    ? await run<{ ok?: boolean }>('todo-child', {
        laneId: taskLaneId.value,
        taskId: parentTaskId.value,
        title,
      })
    : await run<{ ok?: boolean }>('task-save', {
        laneId: taskLaneId.value,
        taskId: taskId.value || undefined,
        title,
      });
  if (result.ok === false) {
    taskRef.value?.focusTitle();
    return;
  }
  if (continuous) {
    taskTitle.value = '';
    await taskRef.value?.resetForNext();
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

/** 打开类别管理，草稿从命令取。 */
async function openCategoryDialog(): Promise<void> {
  await run('category-open');
  categoryOpen.value = true;
}

/** 删除类别管理里的一行：先确认再让命令立即删除，其下分组回落未分类。 */
async function removeCategoryRow(index: number): Promise<void> {
  const row = categoryRows.value[index];
  if (!row) return;
  const ok = await confirm({
    title: '删除类别',
    body: `「${row.name}」会被删除，它名下的分组归入「未分类」，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) await run('category-del', { index });
}

/** 保存类别管理；若当前选中的类别被删，回退到「全部」。 */
async function saveCategories(): Promise<void> {
  await run('category-save');
  categoryOpen.value = false;
  if (!categories.value.some((item) => item.id === activeCategory.value)) {
    activeCategory.value = 'all';
  }
}

/** 选择导航栏里的一个类别。 */
function selectCategory(id: string): void {
  activeCategory.value = id;
}

/** 折叠或展开类别。 */
function toggleCategoryFold(id: string): void {
  void run('category-fold', { id });
}

/** 把分组拖到导航栏某个类别上：跨类移动（需求 09 的 R09-26）。 */
function onCategoryDrop(categoryId: string, event: DragEvent): void {
  // 只在拖动分组时才接管；拖动的是类别行时要让外层的排序处理器拿到这次 drop。
  if (!dragging.value) return;
  event.preventDefault();
  event.stopPropagation();
  const id = dragging.value;
  cancelDrag();
  const lane = lanes.value.find((item) => item.id === id);
  if (!lane || lane.categoryId === categoryId) return;
  void run('lane-categorize', {
    laneId: id,
    categoryId: categoryId === 'uncategorized' ? '' : categoryId,
  });
}

/** 类别行拖动结束：清掉插入提示与拖动标记，未落下的拖动不再残留。 */
function endCategoryDrag(): void {
  draggingCategory = '';
  catDropHint.value = null;
}

/** 分组拖到导航栏空白处：归入未分类。 */
function onCategoryBlankDrop(event: DragEvent): void {
  if (dragging.value) {
    onCategoryDrop('uncategorized', event);
  } else {
    event.preventDefault();
  }
}

/** 导航栏类别行允许拖放。 */
function onCategoryDragOver(categoryId: string, event: DragEvent): void {
  if (!dragging.value) return;
  const lane = lanes.value.find((item) => item.id === dragging.value);
  if (lane && lane.categoryId === categoryId) return;
  event.preventDefault();
  event.dataTransfer && (event.dataTransfer.dropEffect = 'move');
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
  const result = await run<BoardState>('board-export', { includeDone: !view.value?.hideDone });
  exportText.value = result.exportText ?? '';
  exportOpen.value = true;
}

/** 复制导出文本：先写剪贴板，再让命令给提示条。 */
async function copyExport(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    await run('board-export', { copy: true });
  } catch (error) {
    console.error('[board] 写入剪贴板失败，已退回手动复制', {
      operation: 'navigator.clipboard.writeText',
      textLength: text.length,
      error,
    });
    // 剪贴板不可用时退回全选，用户按 Ctrl+C 即可复制。
    exportRef.value?.selectAll();
  }
}
</script>

<template>
  <WinFrame label="任务看板" title="任务看板" sub="泳道 · 多级任务 · 双视图同步" window-name="board">
    <template #ctrls>
      <button
        type="button"
        class="wc"
        data-act="window-always-on-top"
        :aria-pressed="alwaysOnTop ? 'true' : 'false'"
        :aria-label="alwaysOnTop ? '取消窗口置顶' : '窗口置顶'"
        :title="alwaysOnTop ? '取消窗口置顶' : '窗口置顶'"
        @click="toggleAlwaysOnTop"
      >
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M16 3l5 5-4 1-4 4 2 5-2 2-4-6-4 4-2-2 4-4-6-4 2-2 5 2 4-4z" />
        </svg>
      </button>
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

    <div class="board" :style="{ zoom: `${zoom}%` }">
      <div class="board-toolbar">
        <h2 class="board-title">任务看板</h2>
        <span class="progress-badge" id="board-progress"><i />完成 {{ view?.done ?? 0 }} / {{ view?.total ?? 0 }}</span>
        <div class="grow" />
        <span class="hint">看板宽度 <b id="lane-w-label">{{ view?.laneWidth ?? 360 }}</b> px · 拖动分组右边缘调整</span>
        <div class="board-zoom" aria-label="看板缩放">
          <button
            type="button"
            class="icon-btn"
            data-act="board-zoom-out"
            aria-label="缩小看板"
            title="缩小看板"
            :disabled="zoom <= MIN_ZOOM"
            @click="changeZoom(-ZOOM_STEP)"
          >
            −
          </button>
          <span class="board-zoom-label">{{ zoom }}%</span>
          <button
            type="button"
            class="icon-btn"
            data-act="board-zoom-in"
            aria-label="放大看板"
            title="放大看板"
            :disabled="zoom >= MAX_ZOOM"
            @click="changeZoom(ZOOM_STEP)"
          >
            +
          </button>
        </div>
        <div class="board-switches">
          <div class="board-switch">
            <span>隐藏已完成</span>
            <button
              type="button"
              class="switch"
              role="switch"
              data-act="board-hide-done"
              :aria-checked="view?.hideDone ? 'true' : 'false'"
              aria-label="隐藏已完成任务"
              @click="toggleHideDone"
            />
          </div>
          <div class="board-switch">
            <span>标题只显示一行</span>
            <button
              type="button"
              class="switch"
              role="switch"
              data-act="board-fold-title"
              :aria-checked="view?.foldTitle ? 'true' : 'false'"
              aria-label="折叠超出一行的任务标题"
              @click="toggleFoldTitle"
            />
          </div>
        </div>
        <button type="button" class="icon-btn" data-act="category-open" aria-label="类别管理" title="类别管理" @click="openCategoryDialog">
          <svg class="od-icon" style="--od-icon-size: 15px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6h18M6 12h15M9 18h12" />
          </svg>
        </button>
        <button type="button" class="icon-btn" data-act="group-open" aria-label="分组管理" title="分组管理" @click="openGroupDialog">
          <AppIcon name="sliders" :size="15" />
        </button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="board-import" @click="openImport">导入 Markdown</button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="board-export" @click="openExport">导出 Markdown</button>
      </div>
      <div class="board-main">
        <button
          v-if="hasCategories && !navOpen"
          type="button"
          class="cat-nav-toggle"
          data-act="cat-nav-open"
          aria-label="展开分类菜单"
          title="展开分类菜单"
          @click="navOpen = true"
        >
          <svg class="od-icon" style="--od-icon-size: 15px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M3 6h18M6 12h15M9 18h12" /></svg>
        </button>
        <nav
          v-if="hasCategories && navOpen"
          class="category-nav"
          id="category-nav"
          aria-label="类别导航"
          :style="{ '--cat-nav-w': `${navWidth}px` }"
          @dragover.prevent
          @drop="onCategoryBlankDrop"
        >
          <div
            class="cat-resizer"
            role="separator"
            aria-orientation="vertical"
            aria-label="调整分类栏宽度"
            @mousedown="startNavResize"
          ></div>
          <div class="cat-nav-head">
            <span class="cat-nav-title">分类</span>
            <div class="grow" />
            <button
              type="button"
              class="icon-btn cat-nav-collapse"
              data-act="cat-nav-close"
              aria-label="隐藏分类菜单"
              title="隐藏分类菜单"
              @click="navOpen = false"
            >
              <svg class="od-icon" style="--od-icon-size: 14px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
            </button>
          </div>
          <button
            type="button"
            class="cat-row"
            data-act="cat-all"
            :data-active="activeCategory === 'all' ? 'true' : 'false'"
            @click="selectCategory('all')"
            @dragover.prevent
            @drop="onCategoryDrop('uncategorized', $event)"
          >
            <span class="cat-name">全部</span>
            <span class="cat-count">{{ view?.lanes.length ?? 0 }}</span>
          </button>
          <div
            v-for="category in categories"
            :key="category.id"
            class="cat-item"
            :data-cid="category.id"
            draggable="true"
            @dragstart="startCategoryDrag(category.id)"
            @dragover="onCategoryRowDragOver(category.id, $event)"
            @dragleave="onCategoryRowDragLeave"
            @dragend="endCategoryDrag"
            @drop="onCategoryRowDrop(category.id, $event)"
          >
            <div
              class="cat-row"
              role="button"
              tabindex="0"
              :class="catDropHint?.id === category.id ? `cat-drop-${catDropHint.side}` : ''"
              data-act="cat-select"
              :data-cid="category.id"
              :data-active="activeCategory === category.id ? 'true' : 'false'"
              @click="selectCategory(category.id)"
              @keydown.enter.prevent="selectCategory(category.id)"
              @keydown.space.prevent="selectCategory(category.id)"
              @dragover="onCategoryDragOver(category.id, $event)"
              @drop="onCategoryDrop(category.id, $event)"
              @contextmenu="openCategoryMenu(category, $event)"
            >
              <button
                type="button"
                class="cat-fold"
                data-act="cat-fold"
                :data-cid="category.id"
                :aria-label="category.folded ? '展开类别' : '折叠类别'"
                @click.stop="toggleCategoryFold(category.id)"
              >
                {{ category.folded ? '▸' : '▾' }}
              </button>
              <span class="cat-dot" :style="{ background: category.color }" />
              <span class="cat-name">{{ category.name }}</span>
              <span class="cat-count">{{ category.laneCount }}</span>
            </div>
          </div>
          <button
            type="button"
            class="cat-row cat-new"
            data-act="cat-new"
            aria-label="新建分类"
            title="新建分类"
            @click="createCategoryFromBlank"
          >
            <AppIcon name="plus" :size="12" />
            <span class="cat-name">新建分类</span>
          </button>
        </nav>
        <div
          class="lanes"
          id="lanes"
        aria-label="任务分组泳道"
        :data-hide-done="view?.hideDone ? 'true' : 'false'"
        :data-fold-title="view?.foldTitle ? 'true' : 'false'"
        :data-drop-index="dropHint ? String(dropHint.index) : undefined"
        :style="{ '--lane-cols': String(columnCount), '--lane-w': `${view?.laneWidth ?? 360}px` }"
        @dragover="onLanesDragOver"
        @dragleave="onLanesDragLeave"
        @drop="onLanesDrop"
      >
        <LaneColumn
          v-for="lane in visibleLanes"
          :key="lane.id"
          :lane="lane"
          :style="laneStyle(lane)"
          :dragging="dragging === lane.id"
          :drop-side="dropSideOf(lane.id)"
          :drop-tail="isDropTail(lane.id)"
          :fold-title="view?.foldTitle"
          @edit="openTaskEditor"
          @child="openChildTaskEditor"
          @dragstart="startDrag"
          @dragover="hoverLane"
          @drop="commitDrop"
          @dragend="cancelDrag"
          @headmenu="openLaneMenu(lane, $event)"
        />
        </div>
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
    <CategoryDialog
      :open="categoryOpen"
      :rows="categoryRows"
      @close="categoryOpen = false"
      @add="run('category-add')"
      @up="run('category-up', { index: $event })"
      @down="run('category-down', { index: $event })"
      @color="(index, color) => run('category-color', { index, color })"
      @rename="(index, name) => run('category-name', { index, name })"
      @remove="removeCategoryRow"
      @save="saveCategories"
    />
    <MdImportDialog
      :open="mdOpen"
      :mode="mdMode"
      @close="mdOpen = false"
      @mode-change="changeImportMode"
      @submit="submitImport"
    />
    <MdExportDialog
      ref="exportRef"
      :open="exportOpen"
      :text="exportText"
      @close="exportOpen = false"
      @copy="copyExport"
    />

    <!-- 分组标题右键菜单：改名、换色、换分类。 -->
    <Teleport to="body">
      <div
        v-if="laneMenu"
        class="board-ctx"
        :style="ctxStyle(laneMenu.x, laneMenu.y, 240, 260)"
        role="menu"
        aria-label="分组操作"
        @click.stop
      >
        <label class="board-ctx-field">
          <span>名称</span>
          <input v-model="laneMenu.name" class="input" aria-label="分组名称" @keydown.enter.prevent="applyLaneEdit" />
        </label>
        <label class="board-ctx-field">
          <span>颜色</span>
          <select v-model="laneMenu.color" aria-label="分组颜色">
            <option v-for="color in LANE_COLORS" :key="color" :value="color">{{ color }}</option>
          </select>
        </label>
        <label v-if="categories.length" class="board-ctx-field">
          <span>分类</span>
          <select v-model="laneMenu.categoryId" aria-label="所属分类">
            <option value="">未分类</option>
            <option v-for="category in categories" :key="category.id" :value="category.id">{{ category.name }}</option>
          </select>
        </label>
        <div class="board-ctx-acts">
          <button type="button" class="btn btn-quiet btn-sm" @click="closeMenus">取消</button>
          <button type="button" class="btn btn-primary btn-sm" @click="applyLaneEdit">保存</button>
        </div>
      </div>
    </Teleport>

    <!-- 类别右键菜单：改名与换色；空白处右键见「新建分类」按钮。 -->
    <Teleport to="body">
      <div
        v-if="categoryMenu"
        class="board-ctx"
        :style="ctxStyle(categoryMenu.x, categoryMenu.y, 240, 220)"
        role="menu"
        aria-label="分类操作"
        @click.stop
      >
        <label class="board-ctx-field">
          <span>名称</span>
          <input v-model="categoryMenu.name" class="input" aria-label="分类名称" @keydown.enter.prevent="applyCategoryEdit" />
        </label>
        <label class="board-ctx-field">
          <span>颜色</span>
          <select v-model="categoryMenu.color" aria-label="分类颜色">
            <option v-for="color in LANE_COLORS" :key="color" :value="color">{{ color }}</option>
          </select>
        </label>
        <div class="board-ctx-acts">
          <button type="button" class="btn btn-quiet btn-sm" @click="closeMenus">取消</button>
          <button type="button" class="btn btn-primary btn-sm" @click="applyCategoryEdit">保存</button>
        </div>
      </div>
    </Teleport>
  </WinFrame>
</template>

<style src="../../styles/modules/09-board.css"></style>
