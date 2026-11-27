<script setup lang="ts">
/**
 * 任务行，看板、今日任务与模板编辑共用的入口。
 *
 * 行本身的渲染、键盘与按钮逻辑在 `TaskRow` 里，这里只固定 board 形态并
 * 把请求事件原样转出，保持调用方使用的 API 不变。
 */
import type { TaskView } from '../api/types';
import TaskRow from './TaskRow.vue';

defineProps<{
  /** 要渲染的任务，含子任务完成统计。 */
  task: TaskView;
  /** 是否隐藏编辑铅笔（模板等不提供逐条编辑的清单使用）。 */
  hideEdit?: boolean;
  /** 是否允许拖动本行；只有看板卡片视图传 `true`。 */
  draggable?: boolean;
  /** 本行是否正被拖动。 */
  dragSource?: boolean;
  /** 任务拖动落点相对本行的位置：`before` 贴上沿、`after` 贴下沿。 */
  dropSide?: 'before' | 'after' | '';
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
  /** 开始拖动本行；参数为任务 id 与原生拖拽事件。 */
  dragstart: [id: string, event: DragEvent];
  /** 拖动结束（含取消），参数为任务 id。 */
  dragend: [id: string];
}>();

/** 转出层级调整，参数顺序与 `TaskRow` 的 level 事件一致。 */
function onLevel(delta: number, id: string): void {
  emit('level', delta, id);
}
</script>

<template>
  <TaskRow
    :task="task"
    :hide-edit="hideEdit"
    :draggable="draggable"
    :drag-source="dragSource"
    :drop-side="dropSide"
    variant="board"
    @toggle="emit('toggle', $event)"
    @edit="emit('edit', $event)"
    @delete="emit('delete', $event)"
    @level="onLevel"
    @dragstart="(id, event) => emit('dragstart', id, event)"
    @dragend="emit('dragend', $event)"
  />
</template>
