<script setup lang="ts">
/**
 * 任务清单容器，看板分组、今日任务与模板编辑共用的唯一入口。
 *
 * 负责三件重复的事：按显示顺序渲染任务行（`TaskRow`）、空态提示、Markdown 编辑区
 * 与卡片清单的二选一。行的渲染与按键逻辑在 `TaskRow` 里；本组件不发任何命令，
 * 所有操作原样转出，模式状态由 Rust 视图持有（受控只读）。
 */
import { computed } from 'vue';

import type { TaskView } from '../api/types';
import type { useTaskDrag } from '../composables/useTaskDrag';
import TaskRow from './TaskRow.vue';

/** 拖拽控制器：[`useTaskDrag`](../composables/useTaskDrag.ts) 的返回值。 */
type TaskDragController = ReturnType<typeof useTaskDrag>;

const props = withDefaults(
  defineProps<{
  /** 要渲染的任务数组，顺序即显示顺序。 */
  tasks: TaskView[];
  /** 清单为空时的提示文案；不传则不显示空态。 */
  emptyText?: string;
  /** 空态元素的 class，用于各场景的既有样式钩子。 */
  emptyClass?: string;
  /** 是否允许拖动本行；只有看板卡片视图传 `true`。 */
  draggable?: boolean;
  /** 正在拖动的任务 id，空串表示没有拖动。 */
  draggingId?: string;
  /** 某条任务行的落点方向；返回空串表示该行没有落点横线。 */
  dropSideOf?: (taskId: string) => 'before' | 'after' | '';
  /** 某条任务行是否是「成为子任务」的落点；为真时整行描边。 */
  dropChildOf?: (taskId: string) => boolean;
  /**
   * 拖拽控制器（推荐）：传入后本组件自动接管组内拖拽。
   *
   * 行的 dragstart/dragend、清单区的 dragover/drop 与落点提示全部内置，
   * 视图只负责创建控制器并提供提交回调；与 draggable 系列手工接线互斥，
   * 看板的跨组拖拽仍走手工接线。
   */
  dragController?: TaskDragController;
  /** 是否隐藏编辑铅笔（模板等不提供逐条编辑的清单使用）。 */
  hideEdit?: boolean;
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
  /** 多清单模式下本清单的 id；传入后控制器调用都限定在该清单内。 */
  listId?: string;
}>(),
  {},
);

/** 生效中的控制器：优先内置拖拽，回落到视图手工接线。 */
const drag = props.dragController;
/** 本清单的 id（多清单模式）；透传给控制器调用。 */
const listId = computed(() => props.listId ?? '');

const emit = defineEmits<{
  /** 请求切换完成状态，参数为任务 id。 */
  toggle: [id: string];
  /** 请求编辑标题，参数为任务 id。 */
  edit: [id: string];
  /** 请求删除任务，参数为任务 id。 */
  delete: [id: string];
  /** 请求调整层级，参数为 ±1（1 降级、-1 升级）与任务 id。 */
  level: [delta: number, id: string];
  /** 开始拖动某行，参数为任务 id 与原生拖拽事件。 */
  dragstart: [id: string, event: DragEvent];
  /** 拖动结束（含取消），参数为任务 id。 */
  dragend: [id: string];
  /** Markdown 文本变化，参数为当前全文。 */
  'md-input': [text: string];
}>();

/** 指针在清单区移动：行上算前后/子任务落点，空白区算末尾追加。 */
function onAreaDragOver(event: DragEvent): void {
  if (!drag) return;
  const row = (event.target as HTMLElement | null)?.closest<HTMLElement>('.task');
  const taskId = row?.dataset.task;
  const laneId = listId.value;
  if (taskId) {
    drag.hoverRow(taskId, event, laneId);
  } else {
    drag.hoverBlank(event, laneId);
  }
}

/** 在清单区释放：交给控制器的提交回调。 */
function onAreaDrop(event: DragEvent): void {
  if (!drag) return;
  event.preventDefault();
  drag.drop();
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
  <template v-else>
    <div
      class="task-tree"
      @dragover="onAreaDragOver"
      @drop="onAreaDrop"
    >
      <TaskRow
        v-for="task in tasks"
        :key="task.id"
        :task="task"
        :hide-edit="hideEdit"
        :draggable="draggable || Boolean(drag)"
        :drag-source="(drag?.draggingId ?? draggingId ?? '') === task.id"
        :drop-side="drag ? drag.dropSideOf(task.id, listId) : dropSideOf ? dropSideOf(task.id) : ''"
        :drop-child="drag ? drag.dropChildOf(task.id, listId) : dropChildOf ? dropChildOf(task.id) : false"
        variant="board"
        @toggle="emit('toggle', $event)"
        @edit="emit('edit', $event)"
        @delete="emit('delete', $event)"
        @level="(delta, id) => emit('level', delta, id)"
        @dragstart="(id, event) => drag ? drag.start(id, event, listId) : emit('dragstart', id, event)"
        @dragend="drag ? drag.end() : emit('dragend', $event)"
      />
      <p v-if="tasks.length === 0 && emptyText" :class="emptyClass">{{ emptyText }}</p>
    </div>
  </template>
</template>
