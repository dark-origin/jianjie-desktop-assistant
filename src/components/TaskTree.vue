<script setup lang="ts">
/**
 * 任务清单容器，看板分组、今日任务与模板编辑共用的唯一入口。
 *
 * 负责三件重复的事：按显示顺序渲染任务行（`TaskRow`）、空态提示、Markdown 编辑区
 * 与卡片清单的二选一。行的渲染与按键逻辑在 `TaskRow` 里；本组件不发任何命令，
 * 所有操作原样转出，模式状态由 Rust 视图持有（受控只读）。
 */
import type { TaskView } from '../api/types';
import TaskRow from './TaskRow.vue';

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
}>();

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
    <TaskRow
      v-for="task in tasks"
      :key="task.id"
      :task="task"
      :hide-edit="hideEdit"
      :draggable="draggable"
      :drag-source="draggingId === task.id"
      :drop-side="dropSideOf ? dropSideOf(task.id) : ''"
      :drop-child="dropChildOf ? dropChildOf(task.id) : false"
      variant="board"
      @toggle="emit('toggle', $event)"
      @edit="emit('edit', $event)"
      @delete="emit('delete', $event)"
      @level="(delta, id) => emit('level', delta, id)"
      @dragstart="(id, event) => emit('dragstart', id, event)"
      @dragend="emit('dragend', $event)"
    />
    <p v-if="tasks.length === 0 && emptyText" :class="emptyClass">{{ emptyText }}</p>
  </template>
</template>
