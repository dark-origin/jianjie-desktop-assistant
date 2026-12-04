/**
 * 看板任务拖拽共享控制器（多清单模式）。
 *
 * 拖拽跨分组发生：源分组实例拖起任务，目标分组实例计算落点、提交命令，
 * 所以控制器必须是模块级单例，所有 `LaneColumn` 里的 `TaskList` 共用这一份。
 * 单例惰性创建：Pinia store 与组件生命周期钩子都要等应用就绪后才能用，
 * 模块顶层直接调用会抛错拖垮整个窗口（表现为页面空白）。
 * 命令分发：组内走 `todo-reorder`，跨组走 `todo-move`；分组排序拖动进行中
 * 或目标是 Markdown 分组时拒绝任务投放。
 */
import { useTaskDrag, type TaskDragCommit } from '../../composables/useTaskDrag';
import { useBoardStore } from '../../stores/useBoardStore';
import type { BoardLaneState } from './dialogTypes';

/** 惰性持有的控制器单例；首次取用时才创建。 */
let instance: ReturnType<typeof useTaskDrag> | null = null;

/**
 * 取看板共享的拖拽控制器；首次调用时创建。
 *
 * `lanes` 每次 dragover 实时取快照，携带 droppable（Markdown 视图拒绝投放）
 * 与 hideDone（隐藏已完成时修正尾部落点横线锚点）。
 */
export function boardTaskDrag(): ReturnType<typeof useTaskDrag> {
  if (!instance) {
    instance = useTaskDrag(
      () => [],
      (taskId, hint) => {
        if (!hint) return;
        const cross = hint.anchorId === '';
        if (cross || hint.fromLaneId !== hint.toLaneId) {
          // 跨组：同组落点不走移动命令；无效落点直接忽略。
          if (hint.fromLaneId === hint.toLaneId && !cross) return;
          void useBoardStore().dispatch('todo-move', {
            fromLane: hint.fromLaneId,
            taskId,
            toLane: hint.toLaneId,
            index: hint.index,
          });
          return;
        }
        if (!hint.anchorId) return;
        void useBoardStore().dispatch('todo-reorder', {
          laneId: hint.fromLaneId,
          taskId,
          anchorId: hint.anchorId,
          before: hint.side === 'before',
          level: hint.level,
        });
      },
      () => {
        const board = useBoardStore();
        const view = board.state as BoardLaneState | null;
        return (view?.lanes ?? []).map((lane) => ({
          id: lane.id,
          tasks: lane.tasks,
          droppable: lane.mode === 'card',
          meta: { hideDone: view?.hideDone === true },
        }));
      },
    );
  }
  return instance;
}

/** 类型便捷导出，供组件声明 prop 类型用。 */
export type BoardTaskDrag = ReturnType<typeof boardTaskDrag>;
export type { TaskDragCommit };
