<script setup lang="ts">
/**
 * 看板单个分组：分组头、快速输入、任务卡或 Markdown 编辑区、右边缘调宽手柄。
 *
 * 结构与原型 `laneHtml()` 逐字对齐（`.lane`、`.lane-head`、`.lane-body`、
 * `.lane-composer`、`.lane-resize`），任务行复用 `TaskTree`。所有操作都发看板命令，
 * 折叠、切换视图、调宽、勾选与层级调整的规则都留在 Mock 里。
 */
import { computed, onBeforeUnmount, ref, watch } from 'vue';

import { LANE_DRAG_TYPE, MAX_QUICK_TASK_LEN, TASK_DRAG_TYPE } from '../../api/contract';
import AppIcon from '../../components/AppIcon.vue';
import TaskTree from '../../components/TaskTree.vue';
import { confirm } from '../../composables/useConfirm';
import { useBoardStore } from '../../stores/useBoardStore';
import type { LaneState } from './dialogTypes';

const props = defineProps<{
  /** 分组视图，含已序列化的 Markdown 文本。 */
  lane: LaneState;
  /** 本分组是否正被拖动。 */
  dragging?: boolean;
  /** 插入竖线贴在本分组的哪一侧；空字符串表示不显示。 */
  dropSide?: 'before' | 'after' | '';
  /** 落点是否在本行末尾的空白区域（竖线仍在右侧）。 */
  dropTail?: boolean;
  /** 正在拖动的任务 id；空串表示当前没有任务拖动。 */
  taskDraggingId?: string;
  /** 任务拖动落点：目标分组、一级任务插入下标与横线方向。 */
  taskHint?: {
    laneId: string;
    index: number;
    anchorId: string;
    side: 'before' | 'after';
  } | null;
}>();

const emit = defineEmits<{
  /** 请求编辑任务（点任务行空白处或铅笔）。 */
  edit: [taskId: string];
  /** 开始拖动本分组。 */
  dragstart: [laneId: string];
  /** 拖动经过本分组的左/右半区，给出插入方向。 */
  dragover: [payload: { id: string; side: 'before' | 'after' }];
  /** 在本分组上释放。 */
  drop: [];
  /** 拖动结束（含取消），用于清理落点提示。 */
  dragend: [];
  /** 开始拖动本分组的某条任务；带原任务 id 与原生事件。 */
  taskDragstart: [laneId: string, taskId: string, event: DragEvent];
  /** 任务拖动经过某条任务行。 */
  taskDragover: [laneId: string, taskId: string, event: DragEvent];
  /** 任务拖动经过本分组空白区。 */
  taskBlankOver: [laneId: string, event: DragEvent];
  /** 在本分组上释放任务。 */
  taskDrop: [laneId: string];
  /** 任务拖动结束。 */
  taskDragend: [laneId: string];
}>();

const board = useBoardStore();

/** 快速输入框里的文字。 */
const quickTitle = ref('');
/** Markdown 编辑区的本地文本；不与视图回写，避免打断输入光标。 */
const mdText = ref(props.lane.mdText);

/**
 * 切到另一个分组或刚切进 Markdown 视图时，取该分组当前序列化的文本。
 *
 * 触发点是 id 或视图模式变化的那一刻：同组持续输入时不回写，避免命令往返
 * 把光标打回文本开头；快速输入新增的任务由 Rust 视图的 `mdText` 携带，
 * 切入 md 读取的就是含新任务的最新文本。
 */
watch(
  () => [props.lane.id, props.lane.mode] as const,
  () => {
    mdText.value = props.lane.mdText;
  },
);

/**
 * 执行一个看板命令，不等待结果（视图由 store 事件整体替换）。
 *
 * @param name 命令 id。
 * @param args 命令入参。
 */
function run(name: string, args: Record<string, unknown>): void {
  void board.dispatch(name, args);
}

/** 快速添加任务：回车提交后清空输入，结果由提示条反馈。 */
function submitQuick(): void {
  const title = quickTitle.value.trim();
  if (!title) return;
  quickTitle.value = '';
  run('lane-task-add', { laneId: props.lane.id, title });
}

/** 勾选任务：整棵子树跟随。 */
function toggleTask(taskId: string): void {
  run('todo-toggle', { laneId: props.lane.id, taskId });
}

/** 调整层级：Tab 降级、Shift+Tab 升级。 */
function levelTask(taskId: string, delta: number): void {
  run('todo-level', { laneId: props.lane.id, taskId, delta });
}

/** 删除任务：先确认再删。 */
async function deleteTask(taskId: string): Promise<void> {
  const task = props.lane.tasks.find((item) => item.id === taskId);
  if (!task) return;
  const ok = await confirm({
    title: '删除任务',
    body: `「${task.title}」及其子任务会一起删除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('todo-delete', { laneId: props.lane.id, taskId });
}

/** 删除分组：先确认，再交给命令处理「至少保留一个」的保护。 */
async function deleteLane(): Promise<void> {
  const ok = await confirm({
    title: '删除分组',
    body: `「${props.lane.name}」里的 ${props.lane.total} 个任务会一起删除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('lane-del', { id: props.lane.id });
}

/** 是否正处于任务拖动（由拖拽数据类型判断，`dragover` 时可同步读取）。 */
function isTaskDrag(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes(TASK_DRAG_TYPE) ?? false;
}

/** 本分组的任务拖动落点；空串表示空落点。 */
const taskHintForLane = computed(() => {
  const hint = props.taskHint;
  return hint && hint.laneId === props.lane.id ? hint : null;
});

/** 拖动经过本分组某条任务行：交给看板窗口算方向与插入下标。 */
function onTaskAreaDragOver(event: DragEvent): void {
  if (!isTaskDrag(event)) return;
  const row = (event.target as HTMLElement | null)?.closest<HTMLElement>('.task');
  if (row?.dataset.task) {
    emit('taskDragover', props.lane.id, row.dataset.task, event);
  } else {
    emit('taskBlankOver', props.lane.id, event);
  }
}

/** 在本分组上释放任务：阻止冒泡，避免触发分组拖动的落点处理。 */
function onTaskAreaDrop(event: DragEvent): void {
  if (!isTaskDrag(event)) return;
  event.preventDefault();
  event.stopPropagation();
  emit('taskDrop', props.lane.id);
}

/** 在本分组上释放：任务拖动期间不提交分组移动。 */
function onLaneDrop(event: DragEvent): void {
  if (isTaskDrag(event)) return;
  event.stopPropagation();
  emit('drop');
}

/** 本分组某条任务行是否显示落点横线及方向。 */
function taskDropSide(taskId: string): 'before' | 'after' | '' {
  const hint = taskHintForLane.value;
  if (!hint || hint.anchorId !== taskId) return '';
  return hint.side;
}

/** 本分组是否处于空白区落点（横线画在任务列表末尾）。 */
const isTaskDragTail = computed(() => Boolean(taskHintForLane.value) && taskHintForLane.value?.anchorId === '');

/** 分组拖动结束（含取消）；任务拖动的 dragend 冒泡不走分组通道。 */
function onLaneDragEnd(event: DragEvent): void {
  if (isTaskDrag(event)) return;
  emit('dragend');
}

/** 开始拖动：只认拖动手柄；任务卡片拖动不进入分组拖动。 */
function onDragStart(event: DragEvent): void {
  if (!(event.target as HTMLElement | null)?.closest('.lane-grip')) return;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData(LANE_DRAG_TYPE, props.lane.id);
    event.dataTransfer.setData('text/plain', props.lane.id);
  }
  emit('dragstart', props.lane.id);
}

/** 拖动经过本分组：按指针在左半区还是右半区给出插入方向。任务拖动期间不产生分组落点。 */
function onDragOver(event: DragEvent): void {
  if (isTaskDrag(event)) return;
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  const side = event.clientX < rect.left + rect.width / 2 ? 'before' : 'after';
  emit('dragover', { id: props.lane.id, side });
}

/** 点任务行空白处打开编辑弹窗；按钮与输入框不触发。 */
function onBodyClick(event: MouseEvent): void {
  const target = event.target as HTMLElement;
  if (target.closest('button,input,textarea,a')) return;
  const row = target.closest('.task') as HTMLElement | null;
  if (row?.dataset.task) emit('edit', row.dataset.task);
}

/** Markdown 输入：把整段文本交给 Mock 解析成任务。 */
function onMdInput(event: Event): void {
  const text = (event.target as HTMLTextAreaElement).value;
  mdText.value = text;
  run('md-mode', { laneId: props.lane.id, text });
}

/** 当前正在进行的宽度拖动。 */
let resizing: { startX: number; startWidth: number } | null = null;

/** 开始拖动右边缘。 */
function startResize(event: PointerEvent): void {
  event.preventDefault();
  resizing = { startX: event.clientX, startWidth: board.state?.laneWidth ?? 360 };
  window.addEventListener('pointermove', onResizeMove);
  window.addEventListener('pointerup', stopResize);
}

/** 拖动中：按位移换算宽度，命令内部再夹 240–600。 */
function onResizeMove(event: PointerEvent): void {
  if (!resizing) return;
  const width = Math.round(resizing.startWidth + (event.clientX - resizing.startX));
  if (width === board.state?.laneWidth) return;
  run('lane-resize', { width });
}

/** 结束拖动并清理监听。 */
function stopResize(): void {
  resizing = null;
  window.removeEventListener('pointermove', onResizeMove);
  window.removeEventListener('pointerup', stopResize);
}

onBeforeUnmount(stopResize);
</script>

<template>
  <article
    class="lane"
    :class="{ dragging }"
    :data-lane="lane.id"
    :data-folded="lane.folded ? 'true' : 'false'"
    :data-drop="dropSide || undefined"
    :data-drop-tail="dropTail ? 'true' : undefined"
    :style="{ '--lane-color': lane.color }"
    @dragover.prevent="onDragOver"
    @drop.prevent="onLaneDrop"
    @dragend="onLaneDragEnd"
  >
    <span v-if="dropSide" class="lane-drop-mark" :data-drop-mark="dropSide" aria-hidden="true" />
    <header class="lane-head">
      <span class="lane-dot" aria-hidden="true" />
      <div>
        <p class="lane-title">{{ lane.name }}</p>
        <p class="lane-count">完成 {{ lane.done }} / {{ lane.total }}</p>
      </div>
      <button
        type="button"
        class="icon-btn"
        data-act="lane-fold"
        :data-lane="lane.id"
        :aria-expanded="lane.folded ? 'false' : 'true'"
        :aria-label="`${lane.folded ? '展开' : '折叠'}${lane.name}`"
        @click="run('lane-fold', { id: lane.id })"
      >
        <AppIcon :name="lane.folded ? 'chevron' : 'down'" :size="15" />
      </button>
      <button
        type="button"
        class="icon-btn"
        data-act="lane-mode"
        :data-lane="lane.id"
        :title="lane.mode === 'md' ? '切到卡片视图' : '切到 Markdown'"
        :aria-label="`${lane.name}：${lane.mode === 'md' ? '切到卡片视图' : '切到 Markdown'}`"
        @click="run('lane-mode', { id: lane.id })"
      >
        <AppIcon :name="lane.mode === 'md' ? 'columns' : 'code'" :size="14" />
      </button>
      <button
        type="button"
        class="icon-btn"
        data-act="lane-del"
        :data-lane="lane.id"
        title="删除分组"
        :aria-label="`删除分组${lane.name}`"
        @click="deleteLane"
      >
        <AppIcon name="trash" :size="14" />
      </button>
      <button
        type="button"
        class="icon-btn lane-grip"
        draggable="true"
        :data-lane-handle="lane.id"
        title="拖动调整分组位置"
        :aria-label="`拖动调整${lane.name}的位置`"
        @dragstart="onDragStart"
      >
        <AppIcon name="grip" :size="15" />
      </button>
    </header>
    <div
      class="lane-body"
      :data-md="lane.mode === 'md' ? '1' : '0'"
      :data-task-drop="isTaskDragTail ? 'tail' : undefined"
      @click="onBodyClick"
      @dragover="onTaskAreaDragOver"
      @drop="onTaskAreaDrop"
    >
      <!-- Markdown 视图自带清单文本框，快速输入框只属于卡片视图 -->
      <form v-if="lane.mode !== 'md'" class="lane-composer" :data-lane-form="lane.id" @submit.prevent="submitQuick">
        <input
          class="input lane-input"
          type="text"
          :maxlength="MAX_QUICK_TASK_LEN"
          placeholder="输入任务，回车添加"
          autocomplete="off"
          :aria-label="`在${lane.name}新增任务`"
          v-model="quickTitle"
        />
      </form>
      <div v-if="lane.mode === 'md'" class="md-wrap">
        <p class="md-hint">- 内容 或 - [ ] 内容 都算未完成，- [x] 表示已完成；缩进两格为下一级</p>
        <textarea
          class="md-editor"
          :data-lane-md="lane.id"
          :aria-label="`${lane.name}的 Markdown 清单`"
          spellcheck="false"
          :value="mdText"
          @input="onMdInput"
        />
      </div>
      <template v-else>
        <TaskTree
          v-for="task in lane.tasks"
          :key="task.id"
          :task="task"
          :draggable="true"
          :drag-source="taskDraggingId === task.id"
          :drop-side="taskDropSide(task.id)"
          @toggle="toggleTask"
          @edit="emit('edit', $event)"
          @delete="deleteTask"
          @level="levelTask(task.id, $event)"
          @dragstart="(id, event) => emit('taskDragstart', props.lane.id, id, event)"
          @dragend="emit('taskDragend', props.lane.id)"
        />
        <p v-if="lane.tasks.length === 0" class="lane-empty">这个分组还没有任务。切换到 Markdown 视图可以直接写清单。</p>
      </template>
    </div>
    <span class="lane-resize" :data-lane-resize="lane.id" role="separator" :aria-label="`拖动调整${lane.name}的宽度`" @pointerdown="startResize" />
  </article>
</template>
