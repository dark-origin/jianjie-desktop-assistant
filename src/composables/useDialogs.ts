/**
 * 应用级弹窗的打开状态。
 *
 * 目前只有「任务详情」弹窗：今日任务窗口与模板编辑都复用同一个 `#dlg-today`，
 * 因此用单例保存当前打开的任务 id，组件只负责渲染与发命令。
 */
import { reactive } from 'vue';

/** 任务详情弹窗状态。 */
export interface TaskDetailState {
  /** 是否打开。 */
  open: boolean;
  /** 正在编辑的任务 id；未打开时为 null。 */
  taskId: string | null;
}

const state = reactive<TaskDetailState>({ open: false, taskId: null });

/**
 * 打开任务详情弹窗。
 *
 * @param taskId 要编辑的任务 id。
 */
export function openTaskDetail(taskId: string): void {
  state.taskId = taskId;
  state.open = true;
}

/** 关闭任务详情弹窗并清空当前任务。 */
export function closeTaskDetail(): void {
  state.open = false;
  state.taskId = null;
}

/** 供组件读取任务详情弹窗状态。 */
export function useDialogs(): {
  /** 弹窗状态。 */
  state: TaskDetailState;
  /** 打开任务详情。 */
  openTaskDetail: typeof openTaskDetail;
  /** 关闭任务详情。 */
  closeTaskDetail: typeof closeTaskDetail;
} {
  return { state, openTaskDetail, closeTaskDetail };
}
