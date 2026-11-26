<script setup lang="ts">
/**
 * 任务行，看板、今日任务、模板与锁屏任务面板共用。
 *
 * 两种 variant 只在 class 名、data-act 与标题结构上不同：`board` 用于看板、
 * 今日任务与模板（`.task` 行），`rail` 用于锁屏任务面板（`.pl-task` 行）。
 * 勾选、删除、层级调整与行内按键只在这里维护一份，避免两处实现漂移。
 */
import { computed } from 'vue';

import type { TaskView } from '../api/types';
import AppIcon from './AppIcon.vue';

const props = defineProps<{
  /** 要渲染的任务；rail 形态只用到 id、title、level、done。 */
  task: TaskView;
  /** 渲染形态：board 为列表行，rail 为锁屏面板行。 */
  variant?: 'board' | 'rail';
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

/** 是否渲染为锁屏任务面板的行。 */
const isRail = computed(() => props.variant === 'rail');

/** 子任务完成百分比，没有子任务时为 0；rail 形态不展示进度。 */
const percent = computed(() => {
  const kids = props.task.children;
  if (!kids || kids.total === 0) return 0;
  return Math.round((kids.done / kids.total) * 100);
});

/** 行的无障碍描述，与原型保持一致；rail 形态的行不可聚焦。 */
const rowLabel = computed(() => `${props.task.title}，第 ${props.task.level} 级`);

/** 勾选按钮的两态描述，两种形态共用同一文案。 */
const toggleLabel = computed(() => `${props.task.done ? '取消完成' : '标记完成'}：${props.task.title}`);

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
  <component
    :is="isRail ? 'li' : 'div'"
    :class="isRail ? 'pl-task' : ['task', { 'is-done': task.done }]"
    :data-task="isRail ? undefined : task.id"
    :data-level="task.level"
    :tabindex="isRail ? undefined : '0'"
    :aria-label="isRail ? undefined : rowLabel"
    @keydown="onKeydown"
  >
    <button
      class="check"
      :data-act="isRail ? 'p-task-toggle' : 'todo-toggle'"
      :data-id="isRail ? task.id : undefined"
      :data-task="isRail ? undefined : task.id"
      :aria-pressed="task.done ? 'true' : 'false'"
      :aria-label="toggleLabel"
      @click="emit('toggle', task.id)"
    >
      <AppIcon name="check" :size="isRail ? 10 : 11" />
    </button>
    <span v-if="isRail" :class="{ 'is-done': task.done }">{{ task.title }}</span>
    <div v-else class="task-main">
      <p class="task-title">{{ task.title }}</p>
      <div v-if="task.children" class="task-meta">
        <span class="subprog">
          <span class="bar"><i :style="{ width: `${percent}%` }"></i></span>
          {{ task.children.done }}/{{ task.children.total }}
        </span>
      </div>
    </div>
    <button
      v-if="!isRail && !hideEdit"
      class="icon-btn task-more"
      data-act="todo-edit"
      :data-task="task.id"
      :aria-label="`编辑任务：${task.title}`"
      @click="emit('edit', task.id)"
    >
      <AppIcon name="edit" :size="13" />
    </button>
    <button
      :class="isRail ? 'pl-del' : 'icon-btn task-del'"
      :data-act="isRail ? 'p-task-del' : 'todo-delete'"
      :data-id="isRail ? task.id : undefined"
      :data-task="isRail ? undefined : task.id"
      :aria-label="isRail ? `移除${task.title}` : `删除任务：${task.title}`"
      @click="emit('delete', task.id)"
    >
      <AppIcon name="close" :size="isRail ? 11 : 13" />
    </button>
  </component>
</template>
