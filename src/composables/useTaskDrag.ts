/**
 * 任务拖拽控制器：落点计算与状态管理，看板分组、今日清单与模板编辑共用。
 *
 * 单清单模式（不传 `lanes`）只管一个扁平数组内部的组内重排；多清单模式
 * （传 `lanes`）额外支持跨清单移动——被拖任务成为目标清单的一级任务。
 * 拖到自己子树内、层级超限时拒绝投放。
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

/** 多清单模式的一条清单描述。 */
export interface TaskDragLane {
  /** 清单 id。 */
  id: string;
  /** 该清单当前的任务行（只读快照）。 */
  tasks: TaskView[];
  /** 是否处于可接受投放的状态（如非 Markdown 视图、没有别的拖拽进行中）。 */
  droppable?: boolean;
  /**
   * 清单级附加上下文，原样透传给提交回调。
   * 看板用它携带「落点横线锚点是否需要按可见行修正」（隐藏已完成时）。
   */
  meta?: {
    /** 尾部落点的横线锚点是否过滤已完成行。 */
    hideDone?: boolean;
  };
}

/** 提交给视图的完整落点：组内细节 + 源/目标清单与跨清单插入下标。 */
export type TaskDragCommit = TaskDropHint & {
  /** 拖动任务原属清单 id；单清单模式为空串。 */
  fromLaneId: string;
  /** 落点所在清单 id；单清单模式为空串。 */
  toLaneId: string;
  /** 跨清单移动时目标清单一级任务里的插入下标；组内重排为 -1。 */
  index: number;
};

/** 任务行右侧多大比例的区域算「成为该行的子任务」；其余区域按上/下半区成为同级。 */
const CHILD_ZONE_RATIO = 0.62;

/**
 * 创建一份任务拖拽状态。
 *
 * @param getTasks 单清单模式的任务快照；多清单模式传空函数或省略意义不大（落点
 *   计算走 `lanes`），保留参数以兼容既有单清单调用方。
 * @param commit 落点提交回调；释放时带上完整落点，null 表示无效落点。
 * @param lanes 多清单模式：清单列表的 getter（每次 dragover 实时调用）。
 * @returns 供视图与 TaskTree 绑定的状态与方法集。
 */
export function useTaskDrag(
  getTasks: () => TaskView[],
  commit: (taskId: string, hint: TaskDragCommit | null) => void | Promise<void>,
  lanes?: () => TaskDragLane[],
) {
  /** 正在拖动的任务 id；空串表示当前没有拖动。 */
  const draggingId = ref('');
  /** 被拖任务原属清单 id；单清单模式恒为空串。 */
  const draggingLaneId = ref('');
  /** 当前落点提示；null 表示没有有效落点。 */
  const hint = ref<TaskDropHint | null>(null);
  /** 落点所在清单 id；null 表示没有有效落点。 */
  const hintLaneId = ref<string | null>(null);
  /** 跨清单落点：目标清单一级任务里的插入下标；组内落点为 -1。 */
  const crossIndex = ref(-1);

  /** 拖动中按 Esc 取消：清状态，不提交。 */
  function onDragKey(event: KeyboardEvent): void {
    if (event.key === 'Escape') end();
  }

  onMounted(() => window.addEventListener('keydown', onDragKey));
  onBeforeUnmount(() => {
    window.removeEventListener('keydown', onDragKey);
  });

  /** 与当前落点完全相同时跳过赋值，避免 dragover 高频重渲染。 */
  function setHint(laneId: string, next: TaskDropHint, index: number): void {
    if (
      hintLaneId.value === laneId &&
      crossIndex.value === index &&
      hint.value &&
      hint.value.anchorId === next.anchorId &&
      hint.value.side === next.side &&
      hint.value.level === next.level &&
      hint.value.child === next.child
    ) {
      return;
    }
    hint.value = next;
    hintLaneId.value = laneId;
    crossIndex.value = index;
  }

  /** 拒绝投放：清掉落点并把光标改成「不可放置」。 */
  function reject(event: DragEvent): void {
    hint.value = null;
    hintLaneId.value = null;
    crossIndex.value = -1;
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
  }

  /** 被拖任务在扁平列表里的子树范围与层数；找不到返回 null。 */
  function subtreeRange(tasks: TaskView[], taskId: string): { start: number; end: number; depth: number } | null {
    const start = tasks.findIndex((task) => task.id === taskId);
    if (start < 0) return null;
    const base = tasks[start].level;
    let end = start;
    let deepest: number = base;
    while (end + 1 < tasks.length && tasks[end + 1].level > base) {
      end += 1;
      deepest = Math.max(deepest, tasks[end].level);
    }
    return { start, end, depth: deepest - base + 1 };
  }

  /**
   * 多清单模式：找清单里某个任务所属一级任务的位置、根 id 与整棵树最后一行 id。
   *
   * `ordinal` 是该根在一级任务里的序号（跨清单插入下标），`lastId` 让 after 横线
   * 贴在树底而不是树内部。
   */
  function rootOfTask(
    tasks: TaskView[],
    taskId: string,
  ): { ordinal: number; rootId: string; lastId: string } | null {
    const at = tasks.findIndex((task) => task.id === taskId);
    if (at < 0) return null;
    for (let index = at; index >= 0; index -= 1) {
      if (tasks[index].level === 1) {
        const ordinal = tasks.slice(0, index).filter((task) => task.level === 1).length;
        let end = index;
        while (end + 1 < tasks.length && tasks[end + 1].level > 1) end += 1;
        return { ordinal, rootId: tasks[index].id, lastId: tasks[end].id };
      }
    }
    return null;
  }

  /** 找拖拽上下文里的清单描述；找不到视为普通单清单。 */
  function laneOf(laneId: string): TaskDragLane | undefined {
    return laneId && lanes ? lanes().find((lane) => lane.id === laneId) : undefined;
  }

  /** 开始拖动：写入拖拽数据并记录状态；已在拖别的清单任务时忽略。 */
  function start(taskId: string, event: DragEvent, laneId = ''): void {
    if (!taskId || draggingId.value) return;
    draggingId.value = taskId;
    draggingLaneId.value = laneId;
    hint.value = null;
    hintLaneId.value = null;
    crossIndex.value = -1;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData(TASK_DRAG_TYPE, taskId);
      event.dataTransfer.setData('text/plain', taskId);
    }
  }

  /** 拖动结束（含取消）：清状态，不提交。 */
  function end(): void {
    draggingId.value = '';
    draggingLaneId.value = '';
    hint.value = null;
    hintLaneId.value = null;
    crossIndex.value = -1;
  }

  /** 指针落在某条任务行上：按上/下半区与左右区域算落点。 */
  function hoverRow(taskId: string, event: DragEvent, laneId = ''): void {
    const drag = draggingId.value;
    if (!drag) return;
    const target = laneOf(laneId);
    if (laneId && (!target || target.droppable === false)) {
      reject(event);
      return;
    }
    const tasks = laneId ? target?.tasks ?? getTasks() : getTasks();
    const hovered = tasks.findIndex((task) => task.id === taskId);
    const rowTask = tasks[hovered];
    const row = (event.target as HTMLElement | null)?.closest<HTMLElement>('.task');
    const rect = row?.getBoundingClientRect();
    if (!rect || !rowTask) return;

    const side: 'before' | 'after' =
      event.clientY >= rect.top + rect.height / 2 ? 'after' : 'before';

    const sameLane = !laneId || laneId === draggingLaneId.value;
    if (!sameLane) {
      // 跨清单：被拖任务成为目标清单一级任务，插在悬停行所属一级任务树前/后。
      const root = rootOfTask(tasks, taskId);
      if (!root) return;
      event.preventDefault();
      if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
      setHint(laneId, {
        anchorId: side === 'after' ? root.lastId : root.rootId,
        side,
        level: 1,
        child: false,
      }, root.ordinal + (side === 'after' ? 1 : 0));
      return;
    }

    const range = subtreeRange(tasks, drag);
    if (!range || (hovered >= range.start && hovered <= range.end)) {
      reject(event);
      return;
    }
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
    setHint(laneId, { anchorId: taskId, side, level, child }, -1);
  }

  /** 指针落在清单空白区：同组成为末尾一级任务；跨清单追加到目标清单末尾。 */
  function hoverBlank(event: DragEvent, laneId = ''): void {
    const drag = draggingId.value;
    if (!drag) return;
    const target = laneOf(laneId);
    if (laneId && (!target || target.droppable === false)) {
      reject(event);
      return;
    }
    const tasks = laneId ? target?.tasks ?? getTasks() : getTasks();
    const sameLane = !laneId || laneId === draggingLaneId.value;
    const range = subtreeRange(tasks, drag);
    if (sameLane) {
      if (!range || range.depth > MAX_TASK_DEPTH) {
        reject(event);
        return;
      }
    }
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
    const roots = tasks.filter((task) => task.level === 1);
    // 同组尾部落点横线贴最后一个一级任务；隐藏已完成时贴最后一个可见根，
    // 否则锚点是被隐藏的已完成行，用户看不到落点提示。
    let anchorId = roots.length > 0 ? roots[roots.length - 1].id : '';
    if (sameLane && laneId && target?.meta?.hideDone) {
      const visible = roots.filter((task) => !task.done);
      anchorId = (visible[visible.length - 1] ?? roots[roots.length - 1])?.id ?? '';
    }
    setHint(
      laneId,
      { anchorId: sameLane ? anchorId : '', side: 'after', level: 1, child: false },
      roots.length,
    );
  }

  /** 在清单上释放：把落点交给提交回调后清状态。 */
  function drop(): void {
    const id = draggingId.value;
    const from = draggingLaneId.value;
    const current = hint.value;
    const to = hintLaneId.value;
    const index = crossIndex.value;
    end();
    if (!id) return;
    if (!current || !to) {
      void commit(id, null);
      return;
    }
    const payload: TaskDragCommit = {
      ...current,
      toLaneId: to,
      fromLaneId: from,
      index,
    };
    void commit(id, payload);
  }

  /** 某行当前的落点横线方向；供 TaskTree 的 dropSideOf 使用。 */
  function dropSideOf(taskId: string, laneId = ''): 'before' | 'after' | '' {
    const current = hint.value;
    if (!current || current.anchorId !== taskId || current.child) return '';
    if (laneId && hintLaneId.value !== laneId) return '';
    return current.side;
  }

  /** 某行是否是「成为子任务」的落点；供 TaskTree 的 dropChildOf 使用。 */
  function dropChildOf(taskId: string, laneId = ''): boolean {
    const current = hint.value;
    if (!current || current.anchorId !== taskId) return false;
    if (laneId && hintLaneId.value !== laneId) return false;
    return current.child === true;
  }

  /** 指定清单是否正处于空白区（尾追）落点。 */
  function isTailOf(laneId: string): boolean {
    return hintLaneId.value === laneId && hint.value?.anchorId === '';
  }

  return {
    draggingId,
    draggingLaneId,
    hint,
    hintLaneId,
    crossIndex,
    start,
    end,
    hoverRow,
    hoverBlank,
    drop,
    dropSideOf,
    dropChildOf,
    isTailOf,
  };
}
