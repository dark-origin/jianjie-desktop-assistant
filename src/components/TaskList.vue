<script setup lang="ts">
/**
 * 任务清单组件（自包含，唯一入口）。
 *
 * 把任务清单的全部能力收在一个文件里：任务行渲染（含锁屏紧凑形态）、
 * 勾选/编辑/删除/层级调整与行内按键、Markdown 编辑区、空态提示，
 * 以及内置的拖拽（组内排序 + 拖到行右侧调整层级；控制器为多清单版时，
 * 配合 `listId` 还支持跨清单拖动，能力由传入的控制器决定）。
 * 本组件不发任何命令，所有操作原样转出，模式状态由 Rust 视图持有（受控只读）。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

import type { TaskView } from '../api/types';
import type { useTaskDrag } from '../composables/useTaskDrag';
import AppIcon from './AppIcon.vue';

/** 拖拽控制器：[`useTaskDrag`](../composables/useTaskDrag.ts) 的返回值。 */
type TaskDragController = ReturnType<typeof useTaskDrag>;

const props = withDefaults(
  defineProps<{
  /** 要渲染的任务数组，顺序即显示顺序。 */
  tasks: TaskView[];
  /** 渲染形态：`board` 为标准列表行（看板/今日/模板），`rail` 为锁屏紧凑行。 */
  variant?: 'board' | 'rail';
  /**
   * 拖拽控制器：传入后自动接管拖拽——组内排序、拖到行右侧成为子任务；
   * 控制器为多清单版且传了 `listId` 时，还支持跨清单拖动。
   * 不传则整份清单不可拖（锁屏、Markdown 视图等）。
   */
  dragController?: TaskDragController;
  /** 多清单模式下本清单的 id；配合多清单控制器启用跨清单拖动。 */
  listId?: string;
  /** 是否显示「新增子任务」按钮；仅看板传入。 */
  allowChild?: boolean;
  /** 是否把超出一行的任务标题折叠成单行省略号；仅看板按窗口开关传入。 */
  foldTitle?: boolean;
  /** 是否渲染 Markdown 编辑区；为真时卡片清单与空态都不渲染。 */
  markdown?: boolean;
  /** Markdown 编辑区的文本（受控值，来自 Rust 视图或窗口的编辑缓冲）。 */
  mdText?: string;
  /** Markdown 编辑区的无障碍描述。 */
  mdLabel?: string;
  /** Markdown 编辑区上的数据钩子，如 `{ 'data-today-md': '1' }`。 */
  mdAttrs?: Record<string, string>;
  /** Markdown 外层的额外 class（`today-md`、`tpl-md` 等）。 */
  mdWrapClass?: string;
  /** 清单为空时的提示文案；不传则不显示空态。 */
  emptyText?: string;
  /** 空态元素的 class，用于各场景的既有样式钩子。 */
  emptyClass?: string;
}>(),
  {},
);

const emit = defineEmits<{
  /** 请求切换完成状态，参数为任务 id。 */
  toggle: [id: string];
  /** 请求编辑标题，参数为任务 id。 */
  edit: [id: string];
  /** 请求删除任务，参数为任务 id。 */
  delete: [id: string];
  /** 请求调整层级，参数为 ±1（1 降级、-1 升级）与任务 id。 */
  level: [delta: number, id: string];
  /** 请求在当前任务下新增子任务。 */
  child: [id: string];
  /** Markdown 文本变化，参数为当前全文。 */
  'md-input': [text: string];
}>();

/* ------------------------------------------------------------------ */
/* 拖拽接线：全由控制器完成，本组件只转发调用                            */
/* ------------------------------------------------------------------ */

/**
 * 生效中的控制器；为空表示本清单不可拖。
 * 用 computed 而非一次性取值：今日窗口按 markdownMode 条件传入控制器，
 * 切换视图时 prop 会从 undefined 变为控制器对象，必须响应式跟踪。
 */
const drag = computed(() => props.dragController);
/** 本组件的卡片清单 DOM 节点；供 WebView 拖放捕获层限定作用范围。 */
const treeRef = ref<HTMLElement | null>(null);
/** Pointer Events 拖拽源：仅在移动超过阈值后才真正启动排序，避免普通点击被当成拖动。 */
const pointerCandidate = ref<{ taskId: string; startX: number; startY: number } | null>(null);
/** 最小有效移动距离（像素），避免点击任务卡时误启动拖拽。 */
const POINTER_DRAG_THRESHOLD = 4;
/** 本清单的 id（多清单模式）；透传给控制器调用。 */
const listId = computed(() => props.listId ?? '');
/** 标准行是否允许拖动：有控制器且不是锁屏紧凑形态。 */
const canDrag = computed(() => props.variant !== 'rail' && Boolean(drag.value));

/**
 * Pointer Events 拖拽入口。Windows WebView 对 HTML5 DnD 只发起始/结束事件，
 * 不派发投放事件；本实现把稳定的指针坐标交给原控制器，规则仍不在组件内。
 */
function taskAtPointer(event: PointerEvent): HTMLElement | null {
  const element = document.elementFromPoint(event.clientX, event.clientY) as HTMLElement | null;
  const task = element?.closest<HTMLElement>('.task') ?? null;
  return task && treeRef.value?.contains(task) ? task : null;
}

function pointerIsInsideTree(event: PointerEvent): boolean {
  const element = document.elementFromPoint(event.clientX, event.clientY);
  return Boolean(element && treeRef.value?.contains(element));
}

function onRowPointerDown(task: TaskView, event: PointerEvent): void {
  if (!canDrag.value || event.button !== 0) return;
  const target = event.target as HTMLElement;
  if (target.closest('button, input, textarea, a')) return;
  pointerCandidate.value = { taskId: task.id, startX: event.clientX, startY: event.clientY };
  // 任务卡不支持行内文字编辑；阻止默认选择行为，避免拖动时高亮标题文字。
  event.preventDefault();
}

function onWindowPointerMove(event: PointerEvent): void {
  const controller = drag.value;
  if (!controller || !canDrag.value) return;
  const candidate = pointerCandidate.value;
  if (candidate && !controller.draggingId.value) {
    const distance = Math.hypot(event.clientX - candidate.startX, event.clientY - candidate.startY);
    if (distance < POINTER_DRAG_THRESHOLD) return;
    controller.start(candidate.taskId, event as unknown as DragEvent, listId.value);
  }
  if (!controller.draggingId.value) return;
  const task = taskAtPointer(event);
  if (task?.dataset.task) {
    event.preventDefault();
    controller.hoverRow(task.dataset.task, event as unknown as DragEvent, listId.value, task);
    return;
  }
  if (pointerIsInsideTree(event)) {
    event.preventDefault();
    controller.hoverBlank(event as unknown as DragEvent, listId.value);
  }
}

function onWindowPointerUp(event: PointerEvent): void {
  const controller = drag.value;
  if (!controller) return;
  const candidate = pointerCandidate.value;
  const task = taskAtPointer(event);
  if (controller.draggingId.value && (task || pointerIsInsideTree(event))) {
    if (task?.dataset.task) {
      controller.hoverRow(task.dataset.task, event as unknown as DragEvent, listId.value, task);
    } else {
      controller.hoverBlank(event as unknown as DragEvent, listId.value);
    }
    event.preventDefault();
    controller.drop();
  }
  if (candidate) {
    pointerCandidate.value = null;
    queueMicrotask(() => {
      if (controller.draggingId.value) {
        controller.end();
      }
    });
  }
}

function onWindowPointerCancel(): void {
  if (pointerCandidate.value || drag.value?.draggingId.value) {
    pointerCandidate.value = null;
    drag.value?.end();
  }
}

onMounted(() => {
  window.addEventListener('pointermove', onWindowPointerMove, { capture: true });
  window.addEventListener('pointerup', onWindowPointerUp, { capture: true });
  window.addEventListener('pointercancel', onWindowPointerCancel, { capture: true });
});

onBeforeUnmount(() => {
  window.removeEventListener('pointermove', onWindowPointerMove, { capture: true });
  window.removeEventListener('pointerup', onWindowPointerUp, { capture: true });
  window.removeEventListener('pointercancel', onWindowPointerCancel, { capture: true });
});

/* ------------------------------------------------------------------ */
/* 行渲染辅助（board 与 rail 两种形态共用一套逻辑）                      */
/* ------------------------------------------------------------------ */

/** 是否渲染为锁屏任务面板的紧凑行。 */
const isRail = computed(() => props.variant === 'rail');
/** 当前在卡片视图收起子树的父任务 id。 */
const collapsedTaskIds = ref(new Set<string>());

/** 有直接子任务时才显示收起与展开按钮。 */
function hasChildren(task: TaskView): boolean {
  return (task.children?.total ?? 0) > 0;
}

/** 某任务是否已收起子树。 */
function isCollapsed(task: TaskView): boolean {
  return collapsedTaskIds.value.has(task.id);
}

/** 切换一棵子树的收起状态；只控制当前组件的视觉展示。 */
function toggleChildren(task: TaskView): void {
  const next = new Set(collapsedTaskIds.value);
  if (next.has(task.id)) next.delete(task.id);
  else next.add(task.id);
  collapsedTaskIds.value = next;
}

/** 上级任务收起时，隐藏其所有后代，但保留父任务本身。 */
const hiddenTaskIds = computed<Set<string>>(() => {
  const hidden = new Set<string>();
  const ancestors: { level: number; collapsed: boolean }[] = [];
  for (const task of props.tasks) {
    while (ancestors.length && ancestors[ancestors.length - 1].level >= task.level) ancestors.pop();
    if (ancestors.some((ancestor) => ancestor.collapsed)) hidden.add(task.id);
    ancestors.push({ level: task.level, collapsed: isCollapsed(task) });
  }
  return hidden;
});

/** 子任务完成百分比，没有子任务时为 0；rail 形态不展示进度。 */
function percentOf(task: TaskView): number {
  if (!task.children || task.children.total === 0) return 0;
  return Math.round((task.children.done / task.children.total) * 100);
}

/** 行的无障碍描述，与原型保持一致；rail 形态的行不可聚焦。 */
function rowLabel(task: TaskView): string {
  return `${task.title}，第 ${task.level} 级`;
}

/** 勾选按钮的两态描述，两种形态共用同一文案。 */
function toggleLabel(task: TaskView): string {
  return `${task.done ? '取消完成' : '标记完成'}：${task.title}`;
}

/** 某行是否是拖动源（拖动中变淡）。 */
function isDragSource(task: TaskView): boolean {
  // draggingId 是 Ref（useTaskDrag 返回普通对象，ref 不自动解包），必须 .value 取值。
  return (drag.value?.draggingId?.value ?? '') === task.id;
}

/** 某行当前的落点横线方向；返回空串表示该行没有落点横线。 */
function dropSideOf(task: TaskView): 'before' | 'after' | '' {
  return drag.value ? drag.value.dropSideOf(task.id, listId.value) : '';
}

/** 某行是否是「成为子任务」的落点；为真时整行描边。 */
function dropChildOf(task: TaskView): boolean {
  return drag.value ? drag.value.dropChildOf(task.id, listId.value) : false;
}

/** 行内按键：只在行本身聚焦时响应，避免抢走按钮的空格/回车。 */
function onRowKeydown(task: TaskView, event: KeyboardEvent): void {
  if (event.target !== event.currentTarget) return;
  if (event.key === 'Tab') {
    event.preventDefault();
    emit('level', event.shiftKey ? -1 : 1, task.id);
    return;
  }
  if (event.key === 'Enter') {
    event.preventDefault();
    emit('edit', task.id);
    return;
  }
  if (event.key === ' ' || event.key === 'Spacebar') {
    event.preventDefault();
    emit('toggle', task.id);
  }
}

/** 转出 Markdown 输入，文本由父层决定何时回写命令。 */
function onMdInput(event: Event): void {
  emit('md-input', (event.target as HTMLTextAreaElement).value);
}
</script>

<template>
  <template v-if="markdown">
    <div class="md-wrap" :class="mdWrapClass">
      <p class="md-hint">- 内容 或 - [ ] 内容 都算未完成，- [x] 表示已完成；缩进两格为下一级</p>
      <textarea
        v-bind="mdAttrs"
        class="md-editor"
        :aria-label="mdLabel"
        spellcheck="false"
        :value="mdText"
        @input="onMdInput"
      />
    </div>
  </template>
  <template v-else-if="isRail">
    <!-- 锁屏紧凑清单：li 行、无拖拽、无层级按键 -->
    <ul class="pl-tasks-list">
      <li
        v-for="task in tasks"
        :key="task.id"
        class="pl-task"
        :data-id="task.id"
      >
        <button
          class="check"
          data-act="p-task-toggle"
          :data-id="task.id"
          :aria-pressed="task.done ? 'true' : 'false'"
          :aria-label="toggleLabel(task)"
          @click="emit('toggle', task.id)"
        >
          <AppIcon name="check" :size="10" />
        </button>
        <span :class="{ 'is-done': task.done }">{{ task.title }}</span>
        <button
          class="pl-del"
          data-act="p-task-del"
          :data-id="task.id"
          :aria-label="`移除${task.title}`"
          @click="emit('delete', task.id)"
        >
          <AppIcon name="close" :size="11" />
        </button>
      </li>
      <li v-if="tasks.length === 0 && emptyText" :class="emptyClass">{{ emptyText }}</li>
    </ul>
  </template>
  <template v-else>
    <div
      ref="treeRef"
      class="task-tree"
      :class="{
        'is-draggable-list': canDrag,
        'is-pointer-dragging': pointerCandidate !== null,
      }"
      :data-fold-title="foldTitle ? 'true' : undefined"
    >
      <div
        v-for="task in tasks"
        :key="task.id"
        class="task"
        :class="{ 'is-done': task.done, 'is-drag-source': isDragSource(task) }"
        :data-task="task.id"
        :data-collapsed="isCollapsed(task) ? 'true' : undefined"
        v-show="!hiddenTaskIds.has(task.id)"
        :data-level="task.level"
        :data-drop-side="dropSideOf(task) || undefined"
        :data-drop-child="dropChildOf(task) ? 'true' : undefined"
        :draggable="undefined"
        tabindex="0"
        :aria-label="rowLabel(task)"
        @pointerdown="onRowPointerDown(task, $event)"
        @keydown="onRowKeydown(task, $event)"
      >
        <button
          class="check"
          data-act="todo-toggle"
          :data-task="task.id"
          :aria-pressed="task.done ? 'true' : 'false'"
          :aria-label="toggleLabel(task)"
          @click="emit('toggle', task.id)"
        >
          <AppIcon name="check" :size="11" />
        </button>
        <div class="task-main">
          <div class="task-line">
            <p class="task-title">{{ task.title }}</p>
            <span v-if="task.children" class="subprog">
              <span class="bar"><i :style="{ width: `${percentOf(task)}%` }"></i></span>
              {{ task.children.done }}/{{ task.children.total }}
            </span>
          </div>
        </div>
        <div class="task-actions">
          <button
            v-if="hasChildren(task)"
            type="button"
            class="icon-btn task-child-toggle"
            :aria-expanded="isCollapsed(task) ? 'false' : 'true'"
            :aria-label="`${isCollapsed(task) ? '展开' : '折叠'}子任务：${task.title}`"
            :title="isCollapsed(task) ? '展开子任务' : '折叠子任务'"
            @click="toggleChildren(task)"
          >
            <AppIcon :name="isCollapsed(task) ? 'chevron' : 'down'" :size="13" />
          </button>
          <button
            v-if="allowChild && task.level < 3"
            type="button"
            class="icon-btn task-add-child"
            :data-act="'todo-child'"
            :data-task="task.id"
            :aria-label="`在${task.title}下新增子任务`"
            title="新增子任务"
            @click="emit('child', task.id)"
          >
            <AppIcon name="plus" :size="13" />
          </button>
          <button
            class="icon-btn task-del"
            data-act="todo-delete"
            :data-task="task.id"
            :aria-label="`删除任务：${task.title}`"
            @click="emit('delete', task.id)"
          >
            <AppIcon name="close" :size="13" />
          </button>
        </div>
      </div>
      <p v-if="tasks.length === 0 && emptyText" :class="emptyClass">{{ emptyText }}</p>
    </div>
  </template>
</template>

<style scoped>
/* ==================================================================== */
/* 任务行样式：组件自持，所有使用方（看板/今日/模板）视觉完全一致。       */
/* 来源：原 styles/board.css（行主体）、styles/host.css（落点提示）、     */
/* styles/modules/09-board.css（拖拽光标与容器间距），属性原样迁移。     */
/* ==================================================================== */

/* 清单容器：统一行间距（原仅看板分组列有，现在今日/模板也一致） */
.task-tree {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

/* ---------- 行主体 ---------- */

.task {
  position: relative;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: 8px;
  align-items: center;
  padding: 6px 8px 6px 9px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 9px;
  cursor: default;
  transition: border-color 140ms, background 140ms, box-shadow 140ms;
}

.task:hover {
  border-color: var(--border-strong);
  background: var(--panel);
}

.task:focus-visible {
  outline: 2px solid var(--accent-deep);
  outline-offset: 1px;
}

/* 二三级缩进、层级标签与连线：让父子关系在密集任务中仍可一眼分辨。 */
.task[data-level="2"] {
  margin-left: 24px;
  border-left: 3px solid color-mix(in srgb, var(--accent) 45%, var(--border));
}

.task[data-level="3"] {
  margin-left: 48px;
  border-left: 3px solid color-mix(in srgb, var(--accent) 65%, var(--border));
  background: color-mix(in srgb, var(--surface) 88%, var(--accent-soft));
}

.task[data-level="2"]::before,
.task[data-level="3"]::before {
  content: "";
  position: absolute;
  left: -14px;
  top: -7px;
  bottom: -7px;
  width: 1px;
  background: var(--border-strong);
}

.task[data-level="2"]::after,
.task[data-level="3"]::after {
  content: "";
  position: absolute;
  left: -14px;
  top: 20px;
  width: 11px;
  height: 1px;
  background: var(--border-strong);
}

/* ---------- 勾选框 ---------- */

.check {
  width: 17px;
  height: 17px;
  margin-top: 2px;
  border-radius: 50%;
  border: 1.5px solid var(--border-strong);
  background: transparent;
  color: #fff;
  display: grid;
  place-items: center;
  cursor: pointer;
  flex: none;
  padding: 0;
  transition: background 140ms, border-color 140ms;
}

.check svg {
  opacity: 0;
  transition: opacity 140ms;
}

.task:hover .check svg {
  opacity: 0.35;
  color: var(--muted);
}

.task.is-done .check {
  background: var(--accent-deep);
  border-color: var(--accent-deep);
}

.task.is-done .check svg {
  opacity: 1;
  color: #fff;
}

/* ---------- 标题与子任务进度 ---------- */

.task-main {
  min-width: 0;
}

/* 标题与子任务进度同一行，长标题时进度条跟随而不换行。 */
.task-line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.task-line .task-title {
  flex: 1 1 auto;
}

.task-line .subprog {
  flex: none;
}

.task-title {
  font-size: 13px;
  line-height: 1.5;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

/* 看板可选：标题只占一行，超出部分用省略号，卡片高度因此固定。 */
.task-tree[data-fold-title="true"] .task-title {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.task.is-done .task-title {
  color: var(--muted);
  text-decoration: line-through;
  text-decoration-thickness: 2px;
  text-decoration-color: var(--fg);
  font-weight: 600;
}

.subprog {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 10.5px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.subprog .bar {
  width: 34px;
  height: 3px;
  border-radius: 2px;
  background: var(--border);
  overflow: hidden;
  display: block;
}

.subprog .bar i {
  display: block;
  height: 100%;
  background: var(--accent);
  border-radius: 2px;
}

/* ---------- 操作按钮组：三项收拢成一组 ---------- */

.task-actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 1px 3px;
  border-radius: 7px;
  background: color-mix(in srgb, var(--panel) 78%, transparent);
  opacity: 0;
  transition: opacity 140ms;
}

.task:hover .task-actions,
.task:focus-within .task-actions {
  opacity: 1;
}

.task-child-toggle,
.task-add-child {
  width: 20px;
  height: 20px;
}

.task-child-toggle {
  color: var(--muted);
}

.task-add-child {
  color: var(--accent-text);
}

.task-del {
  width: 20px;
  height: 20px;
  color: var(--muted);
}

.task-del:hover {
  color: #c0392b;
  background: rgba(192, 57, 43, 0.1);
}

/* ---------- 拖拽：抓手光标、拖动源变淡 ---------- */

.task-tree.is-draggable-list .task {
  cursor: grab;
}

/* Pointer 拖拽期间禁止浏览器默认选中文本。 */
.task-tree.is-pointer-dragging {
  user-select: none;
}

.task-tree.is-draggable-list .task:active {
  cursor: grabbing;
}

.task.is-drag-source {
  opacity: 0.55;
  border-style: dashed;
  background: var(--accent-soft);
}

/* ---------- 拖拽落点提示 ---------- */

/* 落点横线：贴目标任务的上沿或下沿，宽度跟随卡片（含二三级缩进）。 */
.task[data-drop-side="before"]::after,
.task[data-drop-side="after"]::after {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  height: 2px;
  border-radius: 1px;
  background: var(--accent-deep);
  pointer-events: none;
  z-index: 5;
}

.task[data-drop-side="before"]::after {
  top: -5px;
}

.task[data-drop-side="after"]::after {
  bottom: -5px;
}

/* 落在任务行右侧：成为该行的子任务，用整行描边代替上/下横线。 */
.task[data-drop-child="true"] {
  outline: 2px solid var(--accent-deep);
  outline-offset: 1px;
}

/* ---------- Markdown 编辑区 ---------- */

.md-wrap {
  display: flex;
  flex-direction: column;
  gap: 6px;
  height: 100%;
  min-height: 180px;
}

.md-hint {
  font-size: 10.5px;
  color: var(--soft);
  line-height: 1.5;
}

.md-editor {
  flex: 1 1 auto;
  width: 100%;
  min-height: 180px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  color: var(--fg);
  font-family: var(--mono);
  font-size: 12px;
  line-height: 1.75;
  padding: 9px 10px;
  resize: none;
}

.md-editor:focus-visible {
  outline: 2px solid var(--accent-deep);
  outline-offset: 1px;
}
</style>
