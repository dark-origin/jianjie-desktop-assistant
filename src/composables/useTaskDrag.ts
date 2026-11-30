/**
 * 单清单内的任务拖拽：落点计算与状态管理，看板分组、今日清单与模板编辑共用。
 *
 * 只管「一个扁平任务数组内部」的组内重排：拖到锚点行前/后成为同级，
 * 落在行右侧区域成为子任务；拖到自己子树内、层级超限时拒绝投放。
 * 跨清单移动不在本组合式函数的范围（看板的跨组走窗口自己的链路）。
 */
import { onBeforeUnmount, onMounted, ref } from 'vue';

import { MAX_TASK_DEPTH, TASK_DRAG_TYPE } from '../api/contract';
import type { TaskView } from '../api/types';

/** 落点提示：横线贴在哪条任务的哪一侧，或成为该行的子任务。 */
export interface TaskDropHint {
  /** 横线贴在哪条任务上；清单尾部落点为空串。 */
  anchorId: string;
  /** 横线贴在目标任务的上沿还是下沿。 */
  side: 'before' | 'after';
  /** 落点层级。 */
  level: number;
  /** 是否落在「成为该行子任务」的区域。 */
  child: boolean;
}

/** 任务行右侧多大比例的区域算「成为该行的子任务」；其余区域按上/下半区成为同级。 */
const CHILD_ZONE_RATIO = 0.62;

/**
 * 创建一份单清单拖拽状态。
 *
 * @param getTasks 取当前清单的只读快照；dragover 阶段实时调用。
 * @param commit 落点提交回调；释放时带上拖动任务与最终落点，为空表示无效落点。
 * @returns 供视图与 TaskTree 绑定的状态与方法集。
 */
export function useTaskDrag(
  getTasks: () => TaskView[],
  commit: (taskId: string, hint: TaskDropHint | null) => void | Promise<void>,
) {
  /** 正在拖动的任务 id；空串表示当前没有拖动。 */
  const draggingId = ref('');
  /** 当前落点提示；null 表示没有有效落点。 */
  const hint = ref<TaskDropHint | null>(null);

  /** 拖动中按 Esc 取消：清状态，不提交。 */
  function onDragKey(event: KeyboardEvent): void {
    if (event.key === 'Escape') end();
  }

  onMounted(() => window.addEventListener('keydown', onDragKey));
  onBeforeUnmount(() => {
    window.removeEventListener('keydown', onDragKey);
  });

  /** 与当前落点完全相同时跳过赋值，避免 dragover 高频重渲染。 */
  function setHint(next: TaskDropHint): void {
    const current = hint.value;
    if (
      current &&
      current.anchorId === next.anchorId &&
      current.side === next.side &&
      current.level === next.level &&
      current.child === next.child
    ) {
      return;
    }
    hint.value = next;
  }

  /** 拒绝投放：清掉落点并把光标改成「不可放置」。 */
  function reject(event: DragEvent): void {
    hint.value = null;
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
  }

  /** 被拖任务在扁平列表里的子树范围与层数；找不到返回 null。 */
  function subtreeRange(taskId: string): { start: number; end: number; depth: number } | null {
    const tasks = getTasks();
    const start = tasks.findIndex((task) => task.id === taskId);
    if (start < 0) return null;
    const base = tasks[start].level;
    let end = start;
    let deepest: number = base;
    while (end + 1 < tasks.length && tasks[end + 1].level > base) {
      end += 1;
      deepest = Math.max(deepest, tasks[end + 0].level);
    }
    return { start, end, depth: deepest - base + 1 };
  }

  /** 开始拖动：写入拖拽数据并记录状态；已在拖别的清单任务时忽略。 */
  function start(taskId: string, event: DragEvent): void {
    if (!taskId || draggingId.value) return;
    draggingId.value = taskId;
    hint.value = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData(TASK_DRAG_TYPE, taskId);
      event.dataTransfer.setData('text/plain', taskId);
    }
  }

  /** 拖动结束（含取消）：清状态，不提交。 */
  function end(): void {
    draggingId.value = '';
    hint.value = null;
  }

  /** 指针落在某条任务行上：按上/下半区与左右区域算落点。 */
  function hoverRow(taskId: string, event: DragEvent): void {
    const drag = draggingId.value;
    if (!drag) return;
    const tasks = getTasks();
    const hovered = tasks.findIndex((task) => task.id === taskId);
    const rowTask = tasks[hovered];
    const row = (event.target as HTMLElement | null)?.closest<HTMLElement>('.task');
    const rect = row?.getBoundingClientRect();
    if (!rect || !rowTask) return;

    const range = subtreeRange(drag);
    if (!range || (hovered >= range.start && hovered <= range.end)) {
      reject(event);
      return;
    }
    const side: 'before' | 'after' =
      event.clientY >= rect.top + rect.height / 2 ? 'after' : 'before';
    // 行右侧区域成为子任务；层级超出上限时不给落点。
    const child =
      event.clientX > rect.left + rect.width * CHILD_ZONE_RATIO &&
      rowTask.level < MAX_TASK_DEPTH;
    const level = child ? rowTask.level + 1 : rowTask.level;
    if (level + range.depth - 1 > MAX_TASK_DEPTH) {
      reject(event);
      return;
    }
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
    setHint({ anchorId: taskId, side, level, child });
  }

  /** 指针落在清单空白区：成为一级任务追加到末尾，横线贴在最后一个一级任务上。 */
  function hoverBlank(event: DragEvent): void {
    const drag = draggingId.value;
    if (!drag) return;
    const tasks = getTasks();
    const range = subtreeRange(drag);
    if (!range) return;
    const roots = tasks.filter((task) => task.level === 1);
    const anchorId = roots.length > 0 ? roots[roots.length - 1].id : '';
    // 落点层级恒为一级；拖动子树自身高度超过一级上限理论上不存在（种子与命令都保证）。
    if (range.depth > MAX_TASK_DEPTH) {
      reject(event);
      return;
    }
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
    setHint({ anchorId, side: 'after', level: 1, child: false });
  }

  /** 在清单上释放：把落点交给提交回调后清状态。 */
  function drop(): void {
    const drag = draggingId.value;
    const current = hint.value;
    end();
    if (!drag) return;
    void commit(drag, current);
  }

  /** 某行当前的落点横线方向；供 TaskTree 的 dropSideOf 使用。 */
  function dropSideOf(taskId: string): 'before' | 'after' | '' {
    const current = hint.value;
    if (!current || current.anchorId !== taskId || current.child) return '';
    return current.side;
  }

  /** 某行是否是「成为子任务」的落点；供 TaskTree 的 dropChildOf 使用。 */
  function dropChildOf(taskId: string): boolean {
    const current = hint.value;
    return Boolean(current) && current?.anchorId === taskId && current?.child === true;
  }

  return { draggingId, hint, start, end, hoverRow, hoverBlank, drop, dropSideOf, dropChildOf };
}
