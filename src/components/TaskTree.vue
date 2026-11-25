<script setup lang="ts">
/**
 * 任务行组件，看板、今日任务与模板编辑共用。
 *
 * DOM 结构照搬原型的 `todoRowHtml()`：`.task` 承载层级与焦点，`.check`
 * 负责勾选，`.task-main` 里是标题与子任务进度，右侧是编辑与删除按钮。
 * 键盘在行本身获得焦点时生效：Tab 调整层级、回车编辑、空格勾选，
 * 与原型 `document` 级按键处理的历史行为一致。
 */
import { computed } from 'vue';

import type { TaskView } from '../api/types';
import AppIcon from './AppIcon.vue';

const props = defineProps<{
  /** 要渲染的任务，含子任务完成统计。 */
  task: TaskView;
  /** 是否隐藏编辑铅笔（模板等不提供逐条编辑的清单使用）。 */
  hideEdit?: boolean;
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
}>();

/** 子任务完成百分比，没有子任务时为 0。 */
const percent = computed(() => {
  const kids = props.task.children;
  if (!kids || kids.total === 0) return 0;
  return Math.round((kids.done / kids.total) * 100);
});

/** 行的无障碍描述，与原型保持一致。 */
const rowLabel = computed(() => `${props.task.title}，第 ${props.task.level} 级`);

/** 行内按键：只在行本身聚焦时响应，避免抢走按钮的空格/回车。 */
function onKeydown(event: KeyboardEvent): void {
  if (event.target !== event.currentTarget) return;

  if (event.key === 'Tab') {
    event.preventDefault();
    emit('level', event.shiftKey ? -1 : 1, props.task.id);
    return;
  }
  if (event.key === 'Enter') {
    event.preventDefault();
    emit('edit', props.task.id);
    return;
  }
  if (event.key === ' ' || event.key === 'Spacebar') {
    event.preventDefault();
    emit('toggle', props.task.id);
  }
}
</script>

<template>
  <div
    class="task"
    :class="{ 'is-done': task.done }"
    :data-task="task.id"
    :data-level="task.level"
    tabindex="0"
    :aria-label="rowLabel"
    @keydown="onKeydown"
  >
    <button
      class="check"
      data-act="todo-toggle"
      :data-task="task.id"
      :aria-pressed="task.done ? 'true' : 'false'"
      :aria-label="task.done ? `取消完成：${task.title}` : `标记完成：${task.title}`"
      @click="emit('toggle', task.id)"
    >
      <AppIcon name="check" :size="11" />
    </button>
    <div class="task-main">
      <p class="task-title">{{ task.title }}</p>
      <div v-if="task.children" class="task-meta">
        <span class="subprog">
          <span class="bar"><i :style="{ width: `${percent}%` }"></i></span>
          {{ task.children.done }}/{{ task.children.total }}
        </span>
      </div>
    </div>
    <button
      v-if="!hideEdit"
      class="icon-btn task-more"
      data-act="todo-edit"
      :data-task="task.id"
      :aria-label="`编辑任务：${task.title}`"
      @click="emit('edit', task.id)"
    >
      <AppIcon name="edit" :size="13" />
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
</template>
